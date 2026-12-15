// DOM traversal surface (Chrome 158, gap/traversal): NodeFilter, NodeIterator, TreeWalker and
// document.createNodeIterator / document.createTreeWalker. The traversal walks the real DOM tree
// through captured Node.prototype accessors (firstChild / nextSibling / ... are rtdom-backed), so
// no tree is reinvented; the WHATWG filtering algorithms (whatToShow bit mask, acceptNode, the
// TreeWalker FILTER_REJECT subtree pruning vs the NodeIterator REJECT==SKIP rule, the filter
// active flag) run here. Per-iterator/-walker state is held in a WeakMap page script cannot
// reach. NodeIterator liveness (the pre-removing "adjust" step) is delegated to the native
// registry via __traversalNative('register', state): Rust adjusts the state's reference /
// pointerBeforeReference on every tree removal (dom_traversal.rs, hooked from range_live::removing).
(function () {
  'use strict';
  const g = globalThis, ns = __tsNs, make = ns.makeNativeFunction;
  const native = g.__traversalNative; delete g.__traversalNative;
  const define = Object.defineProperty, apply = Reflect.apply;
  const TypeErrorValue = TypeError, Exception = ns.DOMException;
  const WeakMapCtor = WeakMap, wmGet = WeakMapCtor.prototype.get, wmSet = WeakMapCtor.prototype.set;

  // Captured native traversal accessors (defended against page-script tampering).
  const NP = g.Node.prototype;
  const getter = (proto, name) => Object.getOwnPropertyDescriptor(proto, name).get;
  const nodeTypeOf = getter(NP, 'nodeType');
  const firstChildOf = getter(NP, 'firstChild'), lastChildOf = getter(NP, 'lastChild');
  const nextSiblingOf = getter(NP, 'nextSibling'), prevSiblingOf = getter(NP, 'previousSibling');
  const parentNodeOf = getter(NP, 'parentNode');
  const firstChild = (node) => apply(firstChildOf, node, []);
  const lastChild = (node) => apply(lastChildOf, node, []);
  const nextSibling = (node) => apply(nextSiblingOf, node, []);
  const prevSibling = (node) => apply(prevSiblingOf, node, []);
  const parentNode = (node) => apply(parentNodeOf, node, []);
  const isNode = (value) => {
    if (value === null || (typeof value !== 'object' && typeof value !== 'function')) return false;
    try { apply(nodeTypeOf, value, []); return true; } catch (_e) { return false; }
  };

  const FILTER_ACCEPT = 1, FILTER_REJECT = 2, FILTER_SKIP = 3;
  const SHOW_ALL = 0xffffffff;

  // --- NodeFilter: a callable that throws on construction, carrying the SHOW_* / FILTER_*
  // constants as own properties (enumerable, non-writable, non-configurable). Chrome exposes
  // no NodeFilter.prototype, so this is built with the 3-argument makeNativeFunction form,
  // which yields a function without a prototype property.
  const NodeFilter = make(function () { throw new TypeErrorValue('Illegal constructor'); }, 'NodeFilter', 0);
  const constants = {
    FILTER_ACCEPT, FILTER_REJECT, FILTER_SKIP,
    SHOW_ALL, SHOW_ELEMENT: 0x1, SHOW_ATTRIBUTE: 0x2, SHOW_TEXT: 0x4, SHOW_CDATA_SECTION: 0x8,
    SHOW_ENTITY_REFERENCE: 0x10, SHOW_ENTITY: 0x20, SHOW_PROCESSING_INSTRUCTION: 0x40,
    SHOW_COMMENT: 0x80, SHOW_DOCUMENT: 0x100, SHOW_DOCUMENT_TYPE: 0x200,
    SHOW_DOCUMENT_FRAGMENT: 0x400, SHOW_NOTATION: 0x800,
  };
  for (const name of Object.keys(constants)) {
    define(NodeFilter, name, { value: constants[name], enumerable: true, writable: false, configurable: false });
  }
  define(g, 'NodeFilter', { value: NodeFilter, writable: true, enumerable: false, configurable: true });

  // --- shared state + filtering ------------------------------------------------------
  const states = new WeakMapCtor();
  const stateOf = (receiver, interfaceName) => {
    const state = apply(wmGet, states, [receiver]);
    if (!state || state.kind !== interfaceName) throw new TypeErrorValue('Illegal invocation');
    return state;
  };
  const toUint32 = (value) => value >>> 0;
  // The filter's return is a Web IDL `unsigned short`, so it is truncated mod 2^16: a value such
  // as 65537 wraps to 1 (= FILTER_ACCEPT), 65538 to 2 (= FILTER_REJECT). whatToShow is an
  // `unsigned long` and keeps toUint32.
  const toUint16 = (value) => (value >>> 0) & 0xffff;
  const coerceFilter = (value) => {
    const kind = native('filterKind', value);
    if (kind === 0) return null;
    if (kind === 1) return { fn: value, object: null };
    if (kind === 2) return { fn: null, object: value };
    throw new TypeErrorValue("Failed to convert value to 'NodeFilter'.");
  };
  // Run the "filter a node" steps: whatToShow bit mask first, then the active-flag-guarded
  // callback. Preserve its unsigned-short result: each walker algorithm handles
  // values other than the three constants according to its own steps.
  const filterNode = (state, node) => {
    if (state.active) throw new Exception("Failed to execute the filter: the request is recursive.", 'InvalidStateError');
    const bit = 1 << (apply(nodeTypeOf, node, []) - 1);
    if ((bit & state.whatToShow) === 0) return FILTER_SKIP;
    if (state.filter === null) return FILTER_ACCEPT;
    state.active = true;
    let result;
    try {
      result = toUint16(state.filter.fn !== null ? apply(state.filter.fn, undefined, [node]) : state.filter.object.acceptNode(node));
    } finally {
      state.active = false;
    }
    return result;
  };

  const accessor = (proto, name, get, set) => define(proto, name, {
    enumerable: true, configurable: true,
    get: make(get, 'get ' + name, 0),
    set: set ? make(set, 'set ' + name, 1) : undefined,
  });
  const methodOf = (proto, name, length, fn) => define(proto, name, {
    value: make(fn, name, length), writable: true, enumerable: true, configurable: true,
  });

  // --- NodeIterator ------------------------------------------------------------------
  const NodeIterator = make(function () { throw new TypeErrorValue('Illegal constructor'); }, 'NodeIterator', 0, true, true);
  const iteratorProto = NodeIterator.prototype;
  define(iteratorProto, Symbol.toStringTag, { value: 'NodeIterator', configurable: true });
  accessor(iteratorProto, 'root', function () { return stateOf(this, 'NodeIterator').root; });
  accessor(iteratorProto, 'referenceNode', function () { return stateOf(this, 'NodeIterator').reference; });
  accessor(iteratorProto, 'pointerBeforeReferenceNode', function () { return stateOf(this, 'NodeIterator').pointerBeforeReference; });
  accessor(iteratorProto, 'whatToShow', function () { return stateOf(this, 'NodeIterator').whatToShow; });
  accessor(iteratorProto, 'filter', function () {
    const state = stateOf(this, 'NodeIterator');
    return state.filter === null ? null : (state.filter.fn !== null ? state.filter.fn : state.filter.object);
  });

  // following / preceding node in tree order within root (inclusive descendants of root).
  const following = (node, root) => {
    const child = firstChild(node);
    if (child) return child;
    let current = node;
    while (current) {
      if (current === root) return null;
      const sibling = nextSibling(current);
      if (sibling) return sibling;
      current = parentNode(current);
    }
    return null;
  };
  const preceding = (node, root) => {
    if (node === root) return null;
    const sibling = prevSibling(node);
    if (sibling) {
      let current = sibling, child = lastChild(current);
      while (child) { current = child; child = lastChild(current); }
      return current;
    }
    return parentNode(node);
  };

  // The NodeIterator "traverse" algorithm; direction true = next, false = previous.
  const traverse = (state, next) => {
    let node = state.reference, before = state.pointerBeforeReference;
    for (;;) {
      if (next) {
        if (before) before = false;
        else { const n = following(node, state.root); if (!n) return null; node = n; }
      } else {
        if (!before) before = true;
        else { const p = preceding(node, state.root); if (!p) return null; node = p; }
      }
      // A recursive filter must not replace the outer traversal's pending state.
      if (state.active) return filterNode(state, node);
      const filtered = node;
      const pending = { __proto__: null, reference: node, pointerBeforeReference: before };
      state.pending = pending;
      let result;
      try { result = filterNode(state, filtered); }
      finally { state.pending = null; }
      node = pending.reference;
      before = pending.pointerBeforeReference;
      if (result === FILTER_ACCEPT) {
        state.reference = node;
        state.pointerBeforeReference = before;
        return filtered;
      }
    }
  };
  methodOf(iteratorProto, 'nextNode', 0, function () { return traverse(stateOf(this, 'NodeIterator'), true); });
  methodOf(iteratorProto, 'previousNode', 0, function () { return traverse(stateOf(this, 'NodeIterator'), false); });
  methodOf(iteratorProto, 'detach', 0, function () { stateOf(this, 'NodeIterator'); });
  // Chrome locks an interface object's `prototype` { writable:false } (F1).
  define(NodeIterator, 'prototype', { writable: false });
  define(g, 'NodeIterator', { value: NodeIterator, writable: true, enumerable: false, configurable: true });

  // --- TreeWalker --------------------------------------------------------------------
  const TreeWalker = make(function () { throw new TypeErrorValue('Illegal constructor'); }, 'TreeWalker', 0, true, true);
  const walkerProto = TreeWalker.prototype;
  define(walkerProto, Symbol.toStringTag, { value: 'TreeWalker', configurable: true });
  accessor(walkerProto, 'root', function () { return stateOf(this, 'TreeWalker').root; });
  accessor(walkerProto, 'whatToShow', function () { return stateOf(this, 'TreeWalker').whatToShow; });
  accessor(walkerProto, 'filter', function () {
    const state = stateOf(this, 'TreeWalker');
    return state.filter === null ? null : (state.filter.fn !== null ? state.filter.fn : state.filter.object);
  });
  accessor(walkerProto, 'currentNode',
    function () { return stateOf(this, 'TreeWalker').current; },
    function (value) {
      const state = stateOf(this, 'TreeWalker');
      if (!isNode(value)) throw new TypeErrorValue("Failed to set the 'currentNode' property on 'TreeWalker': The provided value is not of type 'Node'.");
      state.current = value;
    });

  const traverseChildren = (state, first) => {
    let node = first ? firstChild(state.current) : lastChild(state.current);
    while (node) {
      const result = filterNode(state, node);
      if (result === FILTER_ACCEPT) { state.current = node; return node; }
      if (result === FILTER_SKIP) {
        const child = first ? firstChild(node) : lastChild(node);
        if (child) { node = child; continue; }
      }
      for (;;) {
        const sibling = first ? nextSibling(node) : prevSibling(node);
        if (sibling) { node = sibling; break; }
        const parent = parentNode(node);
        if (parent === null || parent === state.root || parent === state.current) return null;
        node = parent;
      }
    }
    return null;
  };
  methodOf(walkerProto, 'firstChild', 0, function () { return traverseChildren(stateOf(this, 'TreeWalker'), true); });
  methodOf(walkerProto, 'lastChild', 0, function () { return traverseChildren(stateOf(this, 'TreeWalker'), false); });

  const traverseSiblings = (state, next) => {
    let node = state.current;
    if (node === state.root) return null;
    for (;;) {
      let sibling = next ? nextSibling(node) : prevSibling(node);
      while (sibling) {
        node = sibling;
        const result = filterNode(state, node);
        if (result === FILTER_ACCEPT) { state.current = node; return node; }
        sibling = next ? firstChild(node) : lastChild(node);
        if (result === FILTER_REJECT || sibling === null) sibling = next ? nextSibling(node) : prevSibling(node);
      }
      node = parentNode(node);
      if (node === null || node === state.root) return null;
      if (filterNode(state, node) === FILTER_ACCEPT) return null;
    }
  };
  methodOf(walkerProto, 'nextSibling', 0, function () { return traverseSiblings(stateOf(this, 'TreeWalker'), true); });
  methodOf(walkerProto, 'previousSibling', 0, function () { return traverseSiblings(stateOf(this, 'TreeWalker'), false); });

  methodOf(walkerProto, 'parentNode', 0, function () {
    const state = stateOf(this, 'TreeWalker');
    let node = state.current;
    while (node !== null && node !== state.root) {
      node = parentNode(node);
      if (node !== null && filterNode(state, node) === FILTER_ACCEPT) { state.current = node; return node; }
    }
    return null;
  });

  methodOf(walkerProto, 'nextNode', 0, function () {
    const state = stateOf(this, 'TreeWalker');
    let node = state.current, result = FILTER_ACCEPT;
    for (;;) {
      while (result !== FILTER_REJECT) {
        const child = firstChild(node);
        if (!child) break;
        node = child;
        result = filterNode(state, node);
        if (result === FILTER_ACCEPT) { state.current = node; return node; }
      }
      let temp = node, sibling = null;
      while (temp !== null) {
        if (temp === state.root) return null;
        sibling = nextSibling(temp);
        if (sibling !== null) break;
        temp = parentNode(temp);
      }
      if (temp === null) return null;
      node = sibling;
      result = filterNode(state, node);
      if (result === FILTER_ACCEPT) { state.current = node; return node; }
    }
  });

  methodOf(walkerProto, 'previousNode', 0, function () {
    const state = stateOf(this, 'TreeWalker');
    let node = state.current;
    while (node !== state.root) {
      let sibling = prevSibling(node);
      while (sibling !== null) {
        node = sibling;
        let result = filterNode(state, node);
        while (result !== FILTER_REJECT) {
          const child = lastChild(node);
          if (!child) break;
          node = child;
          result = filterNode(state, node);
        }
        if (result === FILTER_ACCEPT) { state.current = node; return node; }
        sibling = prevSibling(node);
      }
      const parent = parentNode(node);
      if (node === state.root || parent === null) return null;
      node = parent;
      if (filterNode(state, node) === FILTER_ACCEPT) { state.current = node; return node; }
    }
    return null;
  });
  define(TreeWalker, 'prototype', { writable: false });
  define(g, 'TreeWalker', { value: TreeWalker, writable: true, enumerable: false, configurable: true });

  // --- factories on Document.prototype -----------------------------------------------
  const brandDocument = ns.domAccessor('nodeType', false, 'Document');
  const factory = (name, interfaceName, proto, extra) => {
    methodOf(Document.prototype, name, 1, function (root, whatToShow, filter) {
      apply(brandDocument, this, []);
      if (arguments.length < 1) throw new TypeErrorValue("Failed to execute '" + name + "' on 'Document': 1 argument required, but only 0 present.");
      if (!isNode(root)) throw new TypeErrorValue("Failed to execute '" + name + "' on 'Document': parameter 1 is not of type 'Node'.");
      const state = {
        kind: interfaceName, root,
        whatToShow: whatToShow === undefined ? SHOW_ALL : toUint32(whatToShow),
        filter: coerceFilter(filter), active: false,
      };
      extra(state, root);
      const instance = Object.create(proto);
      apply(wmSet, states, [instance, state]);
      return instance;
    });
  };
  factory('createNodeIterator', 'NodeIterator', iteratorProto, function (state, root) {
    state.reference = root;
    state.pointerBeforeReference = true;
    state.pending = null;
    // Register for the native pre-removing "adjust" step. Rust holds `state` weakly and
    // rewrites state.reference / state.pointerBeforeReference on each tree removal.
    native('register', state);
  });
  factory('createTreeWalker', 'TreeWalker', walkerProto, function (state, root) {
    state.current = root;
  });
})();
