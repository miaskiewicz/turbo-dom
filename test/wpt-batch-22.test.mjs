// Hooks the per-URL batch-22 WPT-conformance gates under harness/dom-wpt/
// into `npm test`. Each import registers the sibling file's node:test
// subtests in this process (resource closure + baseline drift + oracle
// contract).
await import('../harness/dom-wpt/dom-nodes-movebefore-movebefore-shadow-root.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-movebefore-source-in-picture.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-movebefore-style-roots.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-popover-preserve.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-preserve-render-blocking-script.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-preserve-render-blocking-style.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-style-applies.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-stylesheet-cascade-order.test.mjs');
