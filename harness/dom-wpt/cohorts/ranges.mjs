import { DOCUMENT_CASES } from '../browser-env-document.mjs';
import { RANGE_LOAD_CASES } from '../ranges-load-worker.mjs';

// Pinned WPT DOM range, traversal and collection sources. Test variants must not
// be invented from these source paths: generated tests remain unsupported until
// the shared runner consumes the upstream WPT manifest.
const PATHS = [
  "dom/collections/HTMLCollection-as-prototype.html",
  "dom/collections/HTMLCollection-delete.html",
  "dom/collections/HTMLCollection-detached-root-gc.html",
  "dom/collections/HTMLCollection-empty-name.html",
  "dom/collections/HTMLCollection-iterator.html",
  "dom/collections/HTMLCollection-live-item-removal.html",
  "dom/collections/HTMLCollection-live-mutations.window.js",
  "dom/collections/HTMLCollection-own-props.html",
  "dom/collections/HTMLCollection-supported-property-indices.html",
  "dom/collections/HTMLCollection-supported-property-names.html",
  "dom/collections/childnodes-messagechannel-crash.html",
  "dom/collections/domstringmap-supported-property-names.html",
  "dom/collections/namednodemap-supported-property-names.html",
  "dom/ranges/Range-adopt-test.html",
  "dom/ranges/Range-attribute-nodes.html",
  "dom/ranges/Range-attributes.html",
  "dom/ranges/Range-cloneContents-around-shadow.html",
  "dom/ranges/Range-cloneContents-around-shadow.tentative.html",
  "dom/ranges/Range-cloneContents-in-ShadowRoot.html",
  "dom/ranges/Range-cloneContents.html",
  "dom/ranges/Range-cloneRange.html",
  "dom/ranges/Range-collapse.html",
  "dom/ranges/Range-commonAncestorContainer-2.html",
  "dom/ranges/Range-commonAncestorContainer.html",
  "dom/ranges/Range-compareBoundaryPoints-crash.html",
  "dom/ranges/Range-compareBoundaryPoints.html",
  "dom/ranges/Range-comparePoint-2.html",
  "dom/ranges/Range-comparePoint.html",
  "dom/ranges/Range-constructor.html",
  "dom/ranges/Range-deleteContents-around-shadow.html",
  "dom/ranges/Range-deleteContents-around-shadow.tentative.html",
  "dom/ranges/Range-deleteContents-in-ShadowRoot.html",
  "dom/ranges/Range-deleteContents.html",
  "dom/ranges/Range-detach.html",
  "dom/ranges/Range-expand-shadow.tentative.html",
  "dom/ranges/Range-extractContents-around-shadow.html",
  "dom/ranges/Range-extractContents-around-shadow.tentative.html",
  "dom/ranges/Range-extractContents-dynamic-end.html",
  "dom/ranges/Range-extractContents-in-ShadowRoot.html",
  "dom/ranges/Range-extractContents.html",
  "dom/ranges/Range-in-shadow-after-the-shadow-removed.html",
  "dom/ranges/Range-insertNode-multiple-document-children-crash.html",
  "dom/ranges/Range-insertNode.html",
  "dom/ranges/Range-intersectsNode-2.html",
  "dom/ranges/Range-intersectsNode-binding.html",
  "dom/ranges/Range-intersectsNode-shadow.html",
  "dom/ranges/Range-intersectsNode.html",
  "dom/ranges/Range-isPointInRange.html",
  "dom/ranges/Range-mutations-appendChild.html",
  "dom/ranges/Range-mutations-appendData.html",
  "dom/ranges/Range-mutations-dataChange.html",
  "dom/ranges/Range-mutations-deleteData.html",
  "dom/ranges/Range-mutations-insertBefore.html",
  "dom/ranges/Range-mutations-insertData.html",
  "dom/ranges/Range-mutations-normalize.html",
  "dom/ranges/Range-mutations-removeChild.html",
  "dom/ranges/Range-mutations-replaceChild.html",
  "dom/ranges/Range-mutations-replaceData.html",
  "dom/ranges/Range-mutations-splitText.html",
  "dom/ranges/Range-selectNode-cross-document-crash.html",
  "dom/ranges/Range-selectNode.html",
  "dom/ranges/Range-set.html",
  "dom/ranges/Range-stringifier.html",
  "dom/ranges/Range-surroundContents.html",
  "dom/ranges/Range-test-iframe.html",
  "dom/ranges/StaticRange-constructor.html",
  "dom/ranges/crashtests/Range-deleteContents-when-selecting-shadow-root-all-children.html",
  "dom/ranges/crashtests/Range-setEnd-to-node-removed-by-extractContents.html",
  "dom/ranges/tentative/OpaqueRange-auto-disconnect.html",
  "dom/ranges/tentative/OpaqueRange-basic.html",
  "dom/ranges/tentative/OpaqueRange-disconnect.html",
  "dom/ranges/tentative/OpaqueRange-display-none.html",
  "dom/ranges/tentative/OpaqueRange-geometry-basic.html",
  "dom/ranges/tentative/OpaqueRange-geometry-complexity-and-visibility.html",
  "dom/ranges/tentative/OpaqueRange-geometry-multiline.html",
  "dom/ranges/tentative/OpaqueRange-geometry-mutations.html",
  "dom/ranges/tentative/OpaqueRange-highlight.html",
  "dom/ranges/tentative/OpaqueRange-highlightsFromPoint.html",
  "dom/ranges/tentative/OpaqueRange-interactive-basic.html",
  "dom/ranges/tentative/OpaqueRange-interactive-overlap-and-selection.html",
  "dom/ranges/tentative/OpaqueRange-offset.html",
  "dom/ranges/tentative/OpaqueRange-programmatic-updates.html",
  "dom/ranges/tentative/OpaqueRange-range-updates.html",
  "dom/ranges/tentative/OpaqueRange-supported-elements.html",
  "dom/ranges/tentative/OpaqueRange-unsupported-elements.html",
  "dom/ranges/tentative/OpaqueRange-update-event-order.html",
  "dom/ranges/tentative/OpaqueRange-validation.html",
  "dom/traversal/NodeFilter-constants.html",
  "dom/traversal/NodeIterator-removal-during-filtering.html",
  "dom/traversal/NodeIterator-removal.html",
  "dom/traversal/NodeIterator.html",
  "dom/traversal/TreeWalker-acceptNode-filter-cross-realm-null-browsing-context.html",
  "dom/traversal/TreeWalker-acceptNode-filter-cross-realm.html",
  "dom/traversal/TreeWalker-acceptNode-filter.html",
  "dom/traversal/TreeWalker-basic.html",
  "dom/traversal/TreeWalker-currentNode.html",
  "dom/traversal/TreeWalker-nextNode-detached-currentNode.window.js",
  "dom/traversal/TreeWalker-previousNodeLastChildReject.html",
  "dom/traversal/TreeWalker-previousSiblingLastChildSkip.html",
  "dom/traversal/TreeWalker-realm.html",
  "dom/traversal/TreeWalker-traversal-reject.html",
  "dom/traversal/TreeWalker-traversal-skip-most.html",
  "dom/traversal/TreeWalker-traversal-skip.html",
  "dom/traversal/TreeWalker-walking-outside-a-tree.html",
  "dom/traversal/TreeWalker.html",
  "dom/traversal/unfinished/001.xml",
  "dom/traversal/unfinished/002.xml",
  "dom/traversal/unfinished/003.xml",
  "dom/traversal/unfinished/004.xml",
  "dom/traversal/unfinished/005.xml",
  "dom/traversal/unfinished/006.xml",
  "dom/traversal/unfinished/007.xml",
  "dom/traversal/unfinished/008.xml",
  "dom/traversal/unfinished/009.xml",
  "dom/traversal/unfinished/010.xml"
];

// Only synchronous cases reviewed against both lightweight adapters. These
// checks do not certify runtime behavior; results still require Chrome controls.
const REVIEWED = new Set([
  "dom/traversal/NodeFilter-constants.html",
  "dom/traversal/NodeIterator-removal-during-filtering.html",
  "dom/traversal/TreeWalker-acceptNode-filter.html",
  "dom/traversal/TreeWalker-basic.html",
  "dom/traversal/TreeWalker-previousNodeLastChildReject.html",
  "dom/traversal/TreeWalker-previousSiblingLastChildSkip.html",
  "dom/traversal/TreeWalker-traversal-reject.html",
  "dom/traversal/TreeWalker-traversal-skip-most.html",
  "dom/traversal/TreeWalker-traversal-skip.html",
  "dom/traversal/TreeWalker-walking-outside-a-tree.html",
  "dom/ranges/Range-constructor.html",
  "dom/ranges/Range-detach.html",
  "dom/ranges/Range-attributes.html",
  "dom/ranges/Range-commonAncestorContainer-2.html",
  "dom/ranges/Range-comparePoint-2.html",
  "dom/ranges/Range-intersectsNode-binding.html",
  "dom/ranges/Range-adopt-test.html",
  "dom/ranges/Range-attribute-nodes.html",
  "dom/ranges/Range-mutations-normalize.html",
  "dom/collections/HTMLCollection-own-props.html"
]);

const GENERATED_WINDOW = new Set([
  'dom/traversal/TreeWalker-nextNode-detached-currentNode.window.js',
  'dom/collections/HTMLCollection-live-mutations.window.js',
]);

function decision(path) {
  if (RANGE_LOAD_CASES.includes(path)) return {
    support: { npm: path.endsWith('/Range-intersectsNode-2.html') ? 'reviewed' : 'unreviewed', browserEnv: 'reviewed', chrome: 'reviewed' },
    reason: 'Reviewed synchronous authored-document fixture; load-driven cases require the Range load worker.',
  };
  if (GENERATED_WINDOW.has(path)) return {
    support: { npm: 'reviewed', browserEnv: 'reviewed', chrome: 'reviewed' },
    reason: 'Reviewed synchronous default Window variant; compare engines and validate realm-sensitive failures.',
  };
  if (REVIEWED.has(path) || DOCUMENT_CASES.includes(path)) return {
    support: { npm: 'reviewed', browserEnv: 'reviewed', chrome: 'reviewed' },
    reason: 'Reviewed synchronous fixture; document cases need the authored-HTML adapter. Validate realm-sensitive failures.',
  };
  if (/\/(?:crashtests|unfinished)\//.test(path) || /-crash\.html$/.test(path) || /\.(?:xml|xhtml|svg)$/.test(path) || path.endsWith('/Range-test-iframe.html')) return {
    support: { npm: 'unsupported', browserEnv: 'unsupported', chrome: 'unsupported' },
    reason: 'Crash, support or non-HTML fixture needs a separate execution model.',
  };
  if (path.endsWith('/Range-in-shadow-after-the-shadow-removed.html')) return {
    support: { npm: 'unsupported', browserEnv: 'unsupported', chrome: 'unsupported' },
    reason: 'Both test variants require query-bearing document URLs, which these adapters do not model.',
  };
  if (/cross-realm|\/TreeWalker-realm\.html/.test(path)) return {
    support: { npm: 'unsupported', browserEnv: 'unsupported', chrome: 'unreviewed' },
    reason: 'The local DOM adapters do not model the required iframe realms; the Chrome path is not yet reviewed.',
  };
  return {
    support: { npm: 'unreviewed', browserEnv: 'unreviewed', chrome: 'unreviewed' },
    reason: 'Not yet reviewed for fixture, resource, timing or realm requirements.',
  };
}

export const CASES = Object.freeze(PATHS.map(path => {
  const { support, reason } = decision(path);
  return Object.freeze({ path, support: Object.freeze(support), reason });
}));
