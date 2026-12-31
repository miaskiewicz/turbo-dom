// Hooks the per-URL batch-15 WPT-conformance gates under harness/dom-wpt/
// into `npm test`. Each import registers the sibling file's node:test
// subtests in this process (resource closure + baseline drift + oracle
// contract).
await import('../harness/dom-wpt/dom-nodes-remove-and-adopt-thcrash.test.mjs');
await import('../harness/dom-wpt/dom-ranges-range-clonecontents.test.mjs');
await import('../harness/dom-wpt/dom-ranges-range-deletecontents.test.mjs');
await import('../harness/dom-wpt/dom-ranges-range-extractcontents-dynamic-end.test.mjs');
await import('../harness/dom-wpt/dom-ranges-range-extractcontents.test.mjs');
await import('../harness/dom-wpt/dom-ranges-range-insertnode.test.mjs');
await import('../harness/dom-wpt/dom-ranges-range-surroundcontents.test.mjs');
await import('../harness/dom-wpt/dom-traversal-treewalker-acceptnode-filter-cross-realm-null-browsing-context.test.mjs');
