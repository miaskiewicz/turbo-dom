import {readPrivateElementAttributes,readPrivateElementNamespace} from './dom.mjs';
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
function serializeAttrs(attrs, out, xml, namespaces, skipDefault) {
  if(!xml){
    for(let i=0;i<attrs.length;i++){const a=attrs[i],name=a.prefix?`${a.prefix}:${a.name}`:a.name;out.push(` ${name}="${escapeAttr(a.value,false)}"`);}
    return;
  }
  for (let i=0;i<attrs.length;i++) {
    const a=attrs[i];
    if (skipDefault && a.namespace === XMLNS_NS && !a.prefix) continue;
    let prefix = a.prefix;
    const namespace = a.namespace ?? (prefix === 'xlink' ? 'http://www.w3.org/1999/xlink' : null);
    if (namespace && namespace !== XMLNS_NS) {
      if (namespace === XML_NS) prefix = 'xml';
      else if (!prefix || namespaces.bindings[prefix] !== namespace) {
        let found = '';
        for (const candidate in namespaces.bindings) {
          if (candidate && namespaces.bindings[candidate] === namespace) found = candidate;
        }
        if (found) prefix = found;
        else {
          if (!prefix || namespaces.bindings[prefix] !== undefined) {
            prefix = generatedNamespacePrefix(namespaces);
          }
          namespaces.bindings[prefix] = namespace;
          out.push(` xmlns:${prefix}="${escapeAttr(namespace, true)}"`);
        }
      }
    }
    const name = prefix ? `${prefix}:${a.name}` : a.name;
    out.push(` ${name}="${escapeAttr(a.value, xml)}"`);
  }
}
// An element: its tag, attributes and children. Only HTML elements can be void or
// <template>, keyed on the local name.
function serializeElement(node, out, xml, parentNamespaces) {
  const html = node.__ns === '';
  const local = node.localName;
  let tag = elementTag(node, html), declaration = '', skipDefault = false;
  const attrs = readPrivateElementAttributes(node);
  const namespaces = xml ? serializationNamespaces(parentNamespaces) : null;
  if (xml) {
    const inheritedDefault = namespaces.bindings[''] || '';
    const explicit = createNamespaceBindings(null);
    for (let i=0;i<attrs.length;i++) {const a=attrs[i];if (a.namespace !== XMLNS_NS)continue;
      const prefix = a.prefix ? a.name : '';
      explicit[prefix] = namespaces.bindings[prefix] = a.value;
    }
    const namespace = readPrivateElementNamespace(node), colon = tag.indexOf(':');
    if (colon >= 0 && namespace) {
      let prefix = tag.slice(0, colon);
      if (namespaces.bindings[prefix] !== namespace) {
        if (explicit[prefix] !== undefined) { prefix = generatedNamespacePrefix(namespaces); tag = `${prefix}:${local}`; }
        namespaces.bindings[prefix] = namespace;
        declaration = ` xmlns:${prefix}="${escapeAttr(namespace, true)}"`;
      }
    } else if (namespace !== 'http://www.w3.org/1999/xhtml' || namespaces.bindings[''] !== undefined) {
      const desiredDefault = namespace || '';
      if (desiredDefault === inheritedDefault) {
        skipDefault = explicit[''] !== undefined && explicit[''] !== desiredDefault;
        namespaces.bindings[''] = desiredDefault;
      } else if (namespaces.bindings[''] !== desiredDefault) {
        namespaces.bindings[''] = desiredDefault;
        skipDefault = explicit[''] !== undefined;
        declaration = ` xmlns="${escapeAttr(desiredDefault, true)}"`;
      }
    }
  }
  out.push('<' + tag + declaration);
  serializeAttrs(attrs, out, xml, namespaces, skipDefault);
  if (!xml && html && VOID.has(local)) { out.push('>'); return; }
  const kidsHost = html && local === 'template' && node.content ? node.content : node;
  const children = kidsHost.childNodes;
  if (xml && html && VOID.has(local) && children.length === 0) { out.push(' />'); return; }
  if (xml && !html && children.length === 0) { out.push('/>'); return; }
  out.push('>');
  for (const child of children) serializeNode(child, out, xml, namespaces);
  out.push(`</${tag}>`);
}

function serializeNode(node, out, xml, namespaces) {
  switch (node.nodeType) {
    case 1: // element
      serializeElement(node, out, xml, namespaces);
      break;
    case 4:
      if (xml) { out.push(`<![CDATA[${node.data}]]>`); break; }
      // HTML serializes CDATA as text.
    case 3: { // text
      // raw text keys on the parent's prefix-free local name (Chrome 156: <h:script> escapes)
      const parent = node.parentNode, parentTag = parent && parent.__prefix === undefined && parent.localName;
      out.push(!xml && RAW_TEXT.has(parentTag) ? node.data : escapeText(node.data, xml));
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
