// Chrome 158 DOM traversal surface (NodeIterator, TreeWalker, NodeFilter): presence and
// descriptors of the interface objects, the NodeFilter SHOW_* / FILTER_* constants, the
// document.createNodeIterator / document.createTreeWalker factories, filtering by whatToShow
// and by a function / object filter, FILTER_REJECT subtree pruning (TreeWalker) vs the
// NodeIterator REJECT==SKIP rule, whatToShow coercion, the filter active flag, and the
// NodeIterator pre-removing "adjust" liveness step (both pointer-before-reference branches).
// Serializable result; the Rust conformance test and the Chrome collector share this file.
(function () {
  'use strict';
  const g = globalThis;
  const descriptor = (object, key) => {
    const d = Object.getOwnPropertyDescriptor(object, key);
    if (!d) return null;
    const out = { enumerable: d.enumerable, configurable: d.configurable };
    if ('value' in d) {
      out.kind = 'value';
      out.type = typeof d.value;
      out.writable = d.writable;
      if (typeof d.value === 'function') { out.name = d.value.name; out.length = d.value.length; }
      else if (typeof d.value === 'number') out.value = d.value;
    } else {
      out.kind = 'accessor';
      out.get = typeof d.get;
      out.set = typeof d.set;
    }
    return out;
  };
  const protoName = (object) => {
    const proto = Object.getPrototypeOf(object);
    if (proto === Object.prototype) return 'Object.prototype';
    if (proto === null) return 'null';
    const tag = proto[Symbol.toStringTag];
    return tag ? '[' + tag + ']' : 'other';
  };
  const callThrows = (fn) => { try { fn(); return null; } catch (e) { return e.name || String(e); } };

  // --- interface objects + factories -------------------------------------------------
  const globals = {
    NodeFilter: typeof g.NodeFilter,
    NodeIterator: typeof g.NodeIterator,
    TreeWalker: typeof g.TreeWalker,
    createNodeIterator: descriptor(Document.prototype, 'createNodeIterator'),
    createTreeWalker: descriptor(Document.prototype, 'createTreeWalker'),
    nodeFilterIsConstructorThrows: callThrows(() => new g.NodeFilter()),
    nodeIteratorIsConstructorThrows: callThrows(() => new g.NodeIterator()),
    treeWalkerIsConstructorThrows: callThrows(() => new g.TreeWalker()),
    // Interface objects lock their own `prototype` { writable:false } (F1).
    nodeIteratorPrototypeDescriptor: descriptor(g.NodeIterator, 'prototype'),
    treeWalkerPrototypeDescriptor: descriptor(g.TreeWalker, 'prototype'),
  };

  const constantNames = [
    'SHOW_ALL', 'SHOW_ELEMENT', 'SHOW_ATTRIBUTE', 'SHOW_TEXT', 'SHOW_CDATA_SECTION',
    'SHOW_ENTITY_REFERENCE', 'SHOW_ENTITY', 'SHOW_PROCESSING_INSTRUCTION', 'SHOW_COMMENT',
    'SHOW_DOCUMENT', 'SHOW_DOCUMENT_TYPE', 'SHOW_DOCUMENT_FRAGMENT', 'SHOW_NOTATION',
    'FILTER_ACCEPT', 'FILTER_REJECT', 'FILTER_SKIP',
  ];
  const constantsOn = (object) => {
    const out = {};
    for (const name of constantNames) out[name] = object[name];
    return out;
  };
  const constantDescriptor = descriptor(g.NodeFilter, 'SHOW_ELEMENT');
  const nodeFilterProto = g.NodeFilter.prototype;
  const nodeFilter = {
    onInterface: constantsOn(g.NodeFilter),
    hasPrototype: typeof nodeFilterProto,
    onPrototype: nodeFilterProto ? constantsOn(nodeFilterProto) : null,
    prototypeProto: nodeFilterProto ? protoName(nodeFilterProto) : null,
    toStringTag: nodeFilterProto ? nodeFilterProto[Symbol.toStringTag] : null,
    interfaceProto: protoName(g.NodeFilter),
    constantDescriptor,
  };

  // --- prototype shapes ---------------------------------------------------------------
  const iteratorProto = g.NodeIterator.prototype;
  const walkerProto = g.TreeWalker.prototype;
  const shape = (proto, keys) => {
    const out = { proto: protoName(proto), toStringTag: proto[Symbol.toStringTag], members: {} };
    for (const key of keys) out.members[key] = descriptor(proto, key);
    return out;
  };
  const shapes = {
    NodeIterator: shape(iteratorProto, ['root', 'referenceNode', 'pointerBeforeReferenceNode', 'whatToShow', 'filter', 'nextNode', 'previousNode', 'detach']),
    TreeWalker: shape(walkerProto, ['root', 'whatToShow', 'filter', 'currentNode', 'parentNode', 'firstChild', 'lastChild', 'previousSibling', 'nextSibling', 'previousNode', 'nextNode']),
  };

  // --- build a deterministic tree -----------------------------------------------------
  function buildTree(doc) {
    const root = doc.createElement('div'); root.id = 'r';
    const section = doc.createElement('section'); section.id = 'a';
    const span = doc.createElement('span'); span.id = 'a1'; span.appendChild(doc.createTextNode('x'));
    section.appendChild(span);
    const p = doc.createElement('p'); p.id = 'b'; p.appendChild(doc.createTextNode('y'));
    const comment = doc.createComment('c');
    const em = doc.createElement('em'); em.id = 'd';
    root.appendChild(section); root.appendChild(p); root.appendChild(comment); root.appendChild(em);
    doc.body.appendChild(root);
    return root;
  }
  const label = (node) => node ? (node.nodeType === 1 ? node.id || node.nodeName : node.nodeName) : null;

  function behavior(doc, NodeFilter) {
    const root = buildTree(doc);
    const SHOW_ELEMENT = NodeFilter.SHOW_ELEMENT, SHOW_ALL = NodeFilter.SHOW_ALL;

    // default construction
    const d1 = doc.createNodeIterator(root);
    const defaults = {
      root: label(d1.root) === 'r',
      referenceNode: label(d1.referenceNode) === 'r',
      pointerBeforeReferenceNode: d1.pointerBeforeReferenceNode,
      whatToShow: d1.whatToShow,
      filter: d1.filter,
      detach: d1.detach(),
    };

    // whatToShow coercion
    const coercion = {
      omitted: doc.createNodeIterator(root).whatToShow,
      negativeOne: doc.createNodeIterator(root, -1).whatToShow,
      zero: doc.createNodeIterator(root, 0).whatToShow,
      elementOnly: doc.createNodeIterator(root, SHOW_ELEMENT).whatToShow,
    };

    // NodeIterator forward then backward over elements
    const itEl = doc.createNodeIterator(root, SHOW_ELEMENT);
    const forward = [];
    for (let n = itEl.nextNode(); n; n = itEl.nextNode()) forward.push(label(n));
    const backward = [];
    for (let n = itEl.previousNode(); n; n = itEl.previousNode()) backward.push(label(n));

    // NodeIterator over all nodes with a function filter that SKIPs the section
    const itSkip = doc.createNodeIterator(root, SHOW_ALL, function (node) {
      return node.id === 'a' ? NodeFilter.FILTER_SKIP : NodeFilter.FILTER_ACCEPT;
    });
    const skipSeq = [];
    for (let n = itSkip.nextNode(); n; n = itSkip.nextNode()) skipSeq.push(label(n));

    // NodeIterator REJECT behaves like SKIP (no subtree pruning) — section's span still visits
    const itReject = doc.createNodeIterator(root, SHOW_ELEMENT, function (node) {
      return node.id === 'a' ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT;
    });
    const rejectSeq = [];
    for (let n = itReject.nextNode(); n; n = itReject.nextNode()) rejectSeq.push(label(n));

    // object filter (acceptNode)
    const itObject = doc.createNodeIterator(root, SHOW_ELEMENT, {
      acceptNode: function (node) { return node.id === 'b' ? NodeFilter.FILTER_SKIP : NodeFilter.FILTER_ACCEPT; },
    });
    const objectSeq = [];
    for (let n = itObject.nextNode(); n; n = itObject.nextNode()) objectSeq.push(label(n));

    // active flag: reentrant nextNode throws InvalidStateError
    let activeError = null;
    const itActive = doc.createNodeIterator(root, SHOW_ALL, function () {
      activeError = callThrows(() => itActive.nextNode());
      return NodeFilter.FILTER_ACCEPT;
    });
    itActive.nextNode();

    // TreeWalker element navigation
    const tw = doc.createTreeWalker(root, SHOW_ELEMENT);
    const walkerNav = {
      current: label(tw.currentNode),
      firstChild: label(tw.firstChild()),
      nextSibling: label(tw.nextSibling()),
      parentNode: label(tw.parentNode()),
      lastChild: label(tw.lastChild()),
      previousSibling: label(tw.previousSibling()),
    };
    const twAll = doc.createTreeWalker(root, SHOW_ELEMENT);
    const walkerForward = [];
    for (let n = twAll.nextNode(); n; n = twAll.nextNode()) walkerForward.push(label(n));
    const walkerBackward = [];
    for (let n = twAll.previousNode(); n; n = twAll.previousNode()) walkerBackward.push(label(n));

    // TreeWalker REJECT prunes the whole subtree (span under section never visited)
    const twReject = doc.createTreeWalker(root, SHOW_ELEMENT, function (node) {
      return node.id === 'a' ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT;
    });
    const rejectWalk = [];
    for (let n = twReject.nextNode(); n; n = twReject.nextNode()) rejectWalk.push(label(n));

    // TreeWalker SKIP keeps descendants
    const twSkip = doc.createTreeWalker(root, SHOW_ELEMENT, function (node) {
      return node.id === 'a' ? NodeFilter.FILTER_SKIP : NodeFilter.FILTER_ACCEPT;
    });
    const skipWalk = [];
    for (let n = twSkip.nextNode(); n; n = twSkip.nextNode()) skipWalk.push(label(n));

    // acceptNode returns a Web IDL `unsigned short`, so its value is truncated mod 2^16 before the
    // ACCEPT/REJECT/SKIP decision: 65537 == 1 (ACCEPT), 65538 == 2 (REJECT, prunes the subtree),
    // 65539 == 3 (SKIP, keeps descendants), 65536 == 0 (neither -> SKIP). A ToUint32 coercion would
    // leave 65537 as 65537 and mis-SKIP it.
    const shortSeq = (ret) => {
      const it = doc.createTreeWalker(root, SHOW_ELEMENT, {
        acceptNode: function (node) { return node.id === 'a' ? ret : NodeFilter.FILTER_ACCEPT; },
      });
      const out = [];
      for (let n = it.nextNode(); n; n = it.nextNode()) out.push(label(n));
      return out;
    };
    const shortReturn = {
      accept: shortSeq(65537),
      reject: shortSeq(65538),
      skip: shortSeq(65539),
      wrapZero: shortSeq(65536),
    };

    // TreeWalker currentNode is writable
    const twCurrent = doc.createTreeWalker(root, SHOW_ELEMENT);
    twCurrent.currentNode = root.querySelector('#a1');
    const currentNodeWritable = label(twCurrent.currentNode) === 'a1';
    const parentFromSpan = label(twCurrent.parentNode());

    // pre-removing scenario 1: pointerBeforeReference false, remove an ancestor of the reference
    const root1 = buildTree(doc);
    const it1 = doc.createNodeIterator(root1, SHOW_ELEMENT);
    it1.nextNode(); it1.nextNode(); it1.nextNode(); // r, a(section), a1(span)
    const before1 = { ref: label(it1.referenceNode), pointer: it1.pointerBeforeReferenceNode };
    root1.querySelector('#a').remove();
    const removal1 = {
      before: before1,
      ref: label(it1.referenceNode),
      pointer: it1.pointerBeforeReferenceNode,
      next: label(it1.nextNode()),
    };

    // pre-removing scenario 2: pointerBeforeReference true, remove the reference node itself
    const root2 = buildTree(doc);
    const it2 = doc.createNodeIterator(root2, SHOW_ELEMENT);
    it2.nextNode(); it2.nextNode(); // r, a(section)
    it2.previousNode(); // flips pointer-before-reference true, reference stays a
    const before2 = { ref: label(it2.referenceNode), pointer: it2.pointerBeforeReferenceNode };
    root2.querySelector('#a').remove();
    const removal2 = {
      before: before2,
      ref: label(it2.referenceNode),
      pointer: it2.pointerBeforeReferenceNode,
      next: label(it2.nextNode()),
    };

    // pre-removing no-op: removing a node that is not an ancestor of the reference
    const root3 = buildTree(doc);
    const it3 = doc.createNodeIterator(root3, SHOW_ELEMENT);
    it3.nextNode(); it3.nextNode(); it3.nextNode(); // r, a, a1
    root3.querySelector('#d').remove();
    const removal3 = { ref: label(it3.referenceNode), pointer: it3.pointerBeforeReferenceNode };

    // scenario 4: pointerBeforeReference false, reference is the removed node, and the removed
    // node has a previous sibling with descendants — reference becomes its last inclusive
    // descendant (a text node), and the next traversal climbs out of the emptied subtree.
    const root4 = buildTree(doc);
    const it4 = doc.createNodeIterator(root4, SHOW_ELEMENT);
    it4.nextNode(); it4.nextNode(); it4.nextNode(); it4.nextNode(); // r, a, a1, b(p)
    const before4 = { ref: label(it4.referenceNode), pointer: it4.pointerBeforeReferenceNode };
    root4.querySelector('#b').remove();
    const removal4 = {
      before: before4,
      ref: label(it4.referenceNode),
      pointer: it4.pointerBeforeReferenceNode,
      next: label(it4.nextNode()),
    };

    // scenario 5: pointerBeforeReference true, removed is the last child so there is no
    // following node within root — the step-2 branch falls through to the previous-sibling rule.
    const root5 = buildTree(doc);
    const it5 = doc.createNodeIterator(root5, SHOW_ELEMENT);
    it5.nextNode(); it5.nextNode(); it5.nextNode(); it5.nextNode(); it5.nextNode(); // r, a, a1, b, d
    it5.previousNode(); // reference stays d, pointer-before-reference true
    const before5 = { ref: label(it5.referenceNode), pointer: it5.pointerBeforeReferenceNode };
    root5.querySelector('#d').remove();
    const removal5 = {
      before: before5,
      ref: label(it5.referenceNode),
      pointer: it5.pointerBeforeReferenceNode,
      next: label(it5.nextNode()),
    };

    // scenario 6: pointerBeforeReference true, removed is a deeper node whose following node is
    // found by climbing to an ancestor's next sibling.
    const root6 = buildTree(doc);
    const it6 = doc.createNodeIterator(root6, SHOW_ELEMENT);
    it6.nextNode(); it6.nextNode(); it6.nextNode(); // r, a, a1(span)
    it6.previousNode(); // reference stays a1, pointer-before-reference true
    const before6 = { ref: label(it6.referenceNode), pointer: it6.pointerBeforeReferenceNode };
    root6.querySelector('#a1').remove();
    const removal6 = {
      before: before6,
      ref: label(it6.referenceNode),
      pointer: it6.pointerBeforeReferenceNode,
      next: label(it6.nextNode()),
    };

    return {
      defaults, coercion, forward, backward, skipSeq, rejectSeq, objectSeq,
      activeError, walkerNav, walkerForward, walkerBackward, rejectWalk, skipWalk, shortReturn,
      currentNodeWritable, parentFromSpan, removal1, removal2, removal3, removal4, removal5, removal6,
    };
  }

  const main = behavior(document, g.NodeFilter);

  // Second realm: an about:blank iframe document. Its traversal behavior must agree, run
  // against the realm's own document and NodeFilter.
  let realmsAgree = null;
  try {
    const frame = document.createElement('iframe');
    document.body.appendChild(frame);
    const inner = frame.contentWindow;
    const innerProbe = behavior(inner.document, inner.NodeFilter);
    realmsAgree = JSON.stringify(innerProbe) === JSON.stringify(main);
    frame.remove();
  } catch (e) { realmsAgree = 'error:' + (e && e.name); }

  return JSON.stringify({ globals, nodeFilter, shapes, behavior: main, realmsAgree });
})();
