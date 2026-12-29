import {readPrivateElementAttributes,readPrivateElementNamespace,readPrivateDocumentTypeIdentity} from './dom.mjs';
// HTML serialization for innerHTML / outerHTML (WHATWG-ish fragment serializer).

// HTML "serializes as void" (Chrome 156 includes the legacy basefont / bgsound / frame / keygen).
const VOID = new Set([
  'area', 'base', 'basefont', 'bgsound', 'br', 'col', 'embed', 'frame', 'hr', 'img', 'input',
  'keygen', 'link', 'meta', 'param', 'source', 'track', 'wbr',
]);

// Elements whose content is raw text (not escaped).
const RAW_TEXT = new Set(['style', 'script', 'xmp', 'iframe', 'noembed', 'noframes', 'plaintext']);

function escapeText(s, xml) {
  const escaped = s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  return xml ? escaped : escaped.replace(/ /g, '&nbsp;');
}
// XML keeps NBSP literal and encodes attribute whitespace as character references.
function escapeAttr(s, xml) {
  const escaped = s.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  return xml ? escaped.replace(/\t/g, '&#9;').replace(/\n/g, '&#10;').replace(/\r/g, '&#13;') : escaped.replace(/ /g, '&nbsp;');
}

// The element tag (HTML / SVG / MathML elements serialize their local name, other
// namespaces the qualified name; a createElementNS prefix is kept on all of them —
// Chrome 156: <h:br>, <svg:g>).
function elementTag(node, html) {
  if (node.__prefix !== undefined) return `${node.__prefix}:${node.localName}`;
  const ns = node.__ns;
  return html || ns === 'svg' || ns === 'math' ? node.localName : node.tagName;
}
const XML_NS = 'http://www.w3.org/XML/1998/namespace';
const XMLNS_NS = 'http://www.w3.org/2000/xmlns/';
const createNamespaceBindings = Object.create;

function serializationNamespaces(parent) {
  const bindings = createNamespaceBindings(null);
  bindings.xml = XML_NS;
  if (parent) for (const prefix in parent.bindings) bindings[prefix] = parent.bindings[prefix];
  return {bindings, counter: parent ? parent.counter : {value: 1}};
}

function generatedNamespacePrefix(namespaces) {
  let prefix;
  do { prefix = `ns${namespaces.counter.value++}`; } while (namespaces.bindings[prefix] !== undefined);
  return prefix;
}
function boundNamespacePrefix(namespace,namespaces) {
  let found='';
  for(const candidate in namespaces.bindings) if(candidate&&namespaces.bindings[candidate]===namespace) found=candidate;
  return found;
}
function attributeNamespacePrefix(namespace,prefix,namespaces,out) {
  if (namespace === XML_NS) return 'xml';
  else if (!prefix || namespaces.bindings[prefix] !== namespace) {
    const found=boundNamespacePrefix(namespace,namespaces);
    if (found) prefix = found;
    else {
      if (!prefix || namespaces.bindings[prefix] !== undefined) {
        prefix = generatedNamespacePrefix(namespaces);
      }
      namespaces.bindings[prefix] = namespace;
      out.push(` xmlns:${prefix}="${escapeAttr(namespace, true)}"`);
    }
  }
  return prefix;
}
function serializeHtmlAttrs(attrs,out) {
  for(let i=0;i<attrs.length;i++){const a=attrs[i],name=a.prefix?`${a.prefix}:${a.name}`:a.name;out.push(` ${name}="${escapeAttr(a.value,false)}"`);}
}
function serializeXmlAttr(a,out,xml,namespaces) {
    let prefix = a.prefix;
    const namespace = a.namespace ?? (prefix === 'xlink' ? 'http://www.w3.org/1999/xlink' : null);
    if (namespace && namespace !== XMLNS_NS) {
      prefix=attributeNamespacePrefix(namespace,prefix,namespaces,out);
    }
    const name = prefix ? `${prefix}:${a.name}` : a.name;
    out.push(` ${name}="${escapeAttr(a.value, xml)}"`);
}
function serializeAttrs(attrs, out, xml, namespaces, skipDefault) {
  if(!xml){serializeHtmlAttrs(attrs,out);return;}
  for (let i=0;i<attrs.length;i++) {
    const a=attrs[i];
    if (skipDefault && a.namespace === XMLNS_NS && !a.prefix) continue;
    serializeXmlAttr(a,out,xml,namespaces);
  }
}
// An element: its tag, attributes and children. Only HTML elements can be void or
// <template>, keyed on the local name.
function defaultNamespace(namespace,inheritedDefault,explicit,namespaces) {
  let declaration='',skipDefault=false;
  const desiredDefault = namespace || '';
  if (desiredDefault === inheritedDefault) {
    skipDefault = explicit[''] !== undefined && explicit[''] !== desiredDefault;
    namespaces.bindings[''] = desiredDefault;
  } else if (namespaces.bindings[''] !== desiredDefault) {
    namespaces.bindings[''] = desiredDefault;
    skipDefault = explicit[''] !== undefined;
    declaration = ` xmlns="${escapeAttr(desiredDefault, true)}"`;
  }
  return {declaration,skipDefault};
}
function bindExplicitNamespaces(attrs,namespaces,explicit) {
    for (let i=0;i<attrs.length;i++) {const a=attrs[i];if (a.namespace !== XMLNS_NS)continue;
      const prefix = a.prefix ? a.name : '';
      explicit[prefix] = namespaces.bindings[prefix] = a.value;
    }
}
function elementNamespaces(node,attrs,namespaces,tag,local) {
  let declaration='',skipDefault=false;
  const inheritedDefault = namespaces.bindings[''] || '';
  const explicit = createNamespaceBindings(null);
  bindExplicitNamespaces(attrs,namespaces,explicit);
  const namespace = readPrivateElementNamespace(node), colon = tag.indexOf(':');
  if (colon >= 0 && namespace) {
    let prefix = tag.slice(0, colon);
    if (namespaces.bindings[prefix] !== namespace) {
      if (explicit[prefix] !== undefined) { prefix = generatedNamespacePrefix(namespaces); tag = `${prefix}:${local}`; }
      namespaces.bindings[prefix] = namespace;
      declaration = ` xmlns:${prefix}="${escapeAttr(namespace, true)}"`;
    }
  } else if (namespace !== 'http://www.w3.org/1999/xhtml' || namespaces.bindings[''] !== undefined) {
    ({declaration,skipDefault}=defaultNamespace(namespace,inheritedDefault,explicit,namespaces));
  }
  return {tag,declaration,skipDefault};
}
function serializationChildHost(node,html,local) {
  return html && local === 'template' && node.content ? node.content : node;
}
function serializeEmptyElement(out,xml,html,local,children) {
  if (xml && html && VOID.has(local) && children.length === 0) { out.push(' />'); return true; }
  if (xml && !html && children.length === 0) { out.push('/>'); return true; }
  return false;
}
function serializeElementChildren(node,out,xml,namespaces,html,local,tag) {
  if (!xml && html && VOID.has(local)) { out.push('>'); return; }
  const kidsHost = serializationChildHost(node,html,local);
  const children = kidsHost.childNodes;
  if (serializeEmptyElement(out,xml,html,local,children)) return;
  out.push('>');
  for (const child of children) serializeNode(child, out, xml, namespaces);
  out.push(`</${tag}>`);
}
function serializeElement(node, out, xml, parentNamespaces) {
  const html = node.__ns === '';
  const local = node.localName;
  let tag = elementTag(node, html), declaration = '', skipDefault = false;
  const attrs = readPrivateElementAttributes(node);
  const namespaces = xml ? serializationNamespaces(parentNamespaces) : null;
  if (xml) {
    ({tag,declaration,skipDefault}=elementNamespaces(node,attrs,namespaces,tag,local));
  }
  out.push('<' + tag + declaration);
  serializeAttrs(attrs, out, xml, namespaces, skipDefault);
  serializeElementChildren(node,out,xml,namespaces,html,local,tag);
}

function serializeText(node,out,xml) {
  const parent = node.parentNode, parentTag = parent && parent.__prefix === undefined && parent.localName;
  out.push(!xml && RAW_TEXT.has(parentTag) ? node.data : escapeText(node.data, xml));
}
const doctypeIndexOf = String.prototype.indexOf, doctypeApply = Reflect.apply;
function serializeDoctypeId(value, standard) {
  // DOM-DEVIATION:xml-doctype-id-quotes: Chrome158 retains raw double quotes.
  const quote = standard && doctypeApply(doctypeIndexOf, value, ['"']) >= 0 ? "'" : '"';
  return quote + value + quote;
}
function serializeXmlDoctype(identity) {
  let value = '<!DOCTYPE ' + identity.name;
  if (identity.publicId !== '') value += ' PUBLIC ' + serializeDoctypeId(identity.publicId, identity.standardQuotes);
  if (identity.systemId !== '') {
    if (identity.publicId === '') value += ' SYSTEM';
    value += ' ' + serializeDoctypeId(identity.systemId, identity.standardQuotes);
  }
  return value + '>';
}
function serializeNode(node, out, xml, namespaces) {
  if (xml) {
    const identity = readPrivateDocumentTypeIdentity(node);
    if (identity !== null) { out.push(serializeXmlDoctype(identity)); return; }
  }
  switch (node.nodeType) {
    case 1: // element
      serializeElement(node, out, xml, namespaces);
      break;
    case 4:
      if (xml) { out.push(`<![CDATA[${node.data}]]>`); break; }
      // HTML serializes CDATA as text.
    case 3: { // text
      // raw text keys on the parent's prefix-free local name (Chrome 156: <h:script> escapes)
      serializeText(node,out,xml);
      break;
    }
    case 7: // processing instruction
      out.push(`<?${node.target} ${node.data}?>`);
      break;
    case 8: // comment
      out.push(`<!--${node.data}-->`);
      break;
    case 10: // doctype
      out.push(`<!DOCTYPE ${node.name}>`);
      break;
    case 11: // fragment
      serializeChildren(node, out, xml, namespaces);
      break;
  }
}

function serializeChildren(node, out, xml, namespaces) {
  for (const c of node.childNodes) serializeNode(c, out, xml, namespaces);
}

export function serializeInner(node, xml = false) {
  const out = [];
  if (node.nodeType === 1 && node.localName === 'template' && node.content) {
    serializeChildren(node.content, out, xml);
  } else {
    serializeChildren(node, out, xml);
  }
  return out.join('');
}

export function serializeOuter(node, xml = false) {
  const out = [];
  serializeNode(node, out, xml);
  return out.join('');
}
