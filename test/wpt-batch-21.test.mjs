// Hooks the per-URL batch-21 WPT-conformance gates under harness/dom-wpt/
// into `npm test`. Each import registers the sibling file's node:test
// subtests in this process (resource closure + baseline drift + oracle
// contract). New batches add one `await import(...)` per URL below, or
// their own test/wpt-batch-<N>.test.mjs file.
await import('../harness/dom-wpt/dom-nodes-movebefore-movebefore-into-display-none.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-movebefore-display-contents-detach.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-movebefore-display-lock-preserve.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-movebefore-into-disconnecting-subtree-iframe.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-movebefore-legend-into-content-visibility-hidden.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-movebefore-first-letter-detach.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-movebefore-lang.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-movebefore-nodeiterator.test.mjs');
