// Live collections. Each reads its backing array on every access, so they
// reflect mutations immediately — the exact place happy-dom bleeds liveness bugs.

const collectionArrayValues = Array.prototype.values;
const collectionIterableKey = key => key === 'forEach' || key === 'entries' || key === 'keys' || key === 'values';
function stringKeyMethod(key, getArray, extra, tag) {
  if (key === 'length') return getArray().length;
  if (key === 'item') return function item(i) {
    if (arguments.length === 0) throw new TypeError('item requires an index');
    const index = i >>> 0;
    return getArray()[index] ?? null;
  };
  if (tag !== 'HTMLCollection') {
    if (key === 'forEach') return (cb, thisArg) => getArray().forEach(cb, thisArg);
    if (key === 'entries') return () => getArray().entries();
    if (key === 'keys') return () => getArray().keys();
    if (key === 'values') return () => getArray()[Symbol.iterator]();
  }
  if (key === 'toString') return () => `[object ${tag}]`;
  if (Object.hasOwn(extra, key)) return extra[key](getArray());
  return undefined;
}

let collectionAttribute, collectionIsHtml;
export function installCollectionAccessors(attribute, isHtml) {
  if (!collectionAttribute) { collectionAttribute = attribute; collectionIsHtml = isHtml; }
}
function attr(element, name) { return collectionAttribute(element, name); }
function htmlElement(element) { return collectionIsHtml(element); }
function collectionIndex(key) {
  const value = Number(key);
  return Number.isInteger(value) && value >= 0 && value < 4294967295 && String(value) === key ? value : null;
}
function collectionNames(elements) {
  const names = [], seen = new Set();
  for (const element of elements) {
    const id = attr(element, 'id');
    const name = htmlElement(element) ? attr(element, 'name') : null;
    for (const key of [id, name]) if (key && !seen.has(key)) { seen.add(key); names.push(key); }
  }
  return names;
}
function collectionNamedItem(elements, name) {
  if (!name) return null;
  // DOM-DEVIATION:htmlcollection-id-priority: Chrome 158 prefers a matching ID; see npm-htmlcollection-names evidence.
  return elements.find(element => attr(element, 'id') === name) ??
    elements.find(element => htmlElement(element) && attr(element, 'name') === name) ?? null;
}
function makeLive(getArray, extra = {}, tag = 'NodeList', named = false) {
  const target = {};
  return new Proxy(target, {
    get(_t, key, receiver) {
      if (typeof key === 'string') {
        const index = collectionIndex(key);
        if (index !== null) return getArray()[index];
        const value = stringKeyMethod(key, getArray, extra, tag);
        if (value !== undefined) return value;
        if (Reflect.has(_t, key)) return Reflect.get(_t, key, receiver);
        if (named) return collectionNamedItem(getArray(), key) ?? undefined;
        return undefined;
      }
      if (key === Symbol.iterator) return collectionArrayValues;
      return undefined;
    },
    has(_t, key) {
      if (typeof key === 'string') {
        const index = collectionIndex(key);
        if (index !== null) return index < getArray().length;
        return key === 'length' || key === 'item' || (tag !== 'HTMLCollection' && collectionIterableKey(key)) || Object.hasOwn(extra, key) || Reflect.has(_t, key) || (named && collectionNamedItem(getArray(), key) !== null);
      }
      return key === Symbol.iterator;
    },
    ownKeys() {
      const arr = getArray();
      const indices = [...arr.keys()].map(String);
      if (!named) return indices.concat('length');
      const seen = new Set(indices);
      return indices.concat(collectionNames(arr).filter(name => !seen.has(name)));
    },
    getOwnPropertyDescriptor(_t, key) {
      const arr = getArray();
      if (key === 'length' && !named) return { configurable: true, enumerable: false, value: arr.length };
      if (typeof key === 'string') {
        const index = collectionIndex(key);
        if (index !== null) return index < arr.length ? { configurable: true, enumerable: true, value: arr[index] } : undefined;
        if (named && key !== 'length' && key !== 'item' && key !== 'toString' && (tag === 'HTMLCollection' || !collectionIterableKey(key)) && !Object.hasOwn(extra, key) && !Reflect.has(_t, key)) {
          const value = collectionNamedItem(arr, key);
          if (value !== null) return { configurable: true, enumerable: false, writable: false, value };
        }
      }
      return undefined;
    },
  });
}

export function liveNodeList(getArray) {
  return makeLive(getArray);
}

export function liveHTMLCollection(getArray) {
  return makeLive(getArray, {
    namedItem: () => function namedItem(name) {
      if (arguments.length === 0 || typeof name === 'symbol') throw new TypeError('namedItem requires a string');
      const key = `${name}`;
      return collectionNamedItem(getArray(), key);
    },
  }, 'HTMLCollection', true);
}

// Live NamedNodeMap for Element.attributes. length/indexing read getArray() on
// every access, so React 19's `while (attrs.length) removeAttributeNode(attrs[0])`
// loop sees the map shrink and terminates (a snapshot array never would).
export function liveNamedNodeMap(el, getArray) {
  return makeLive(getArray, {
    getNamedItem: (arr) => (name) => arr.find((a) => a.name === name) ?? null,
    getNamedItemNS: (arr) => (ns, name) => arr.find((a) => a.namespaceURI === (ns == null || ns === '' ? null : String(ns)) && a.localName === String(name)) ?? null,
    setNamedItem: () => (attr) => el.setAttributeNode(attr),
    setNamedItemNS: () => (attr) => el.setAttributeNodeNS(attr),
    removeNamedItem: () => (name) => { const attr = el.getAttributeNode(name); if (!attr) throw new DOMException("Attribute not found", "NotFoundError"); return el.removeAttributeNode(attr); },
    removeNamedItemNS: () => (ns, name) => { const attr = el.getAttributeNodeNS(ns, name); if (!attr) throw new DOMException("Attribute not found", "NotFoundError"); return el.removeAttributeNode(attr); },
  }, 'NamedNodeMap');
}
