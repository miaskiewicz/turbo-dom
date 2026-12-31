// Hooks the per-URL batch-18 WPT-conformance gates under harness/dom-wpt/
// into `npm test`. Each import registers the sibling file's node:test
// subtests in this process (resource closure + baseline drift + oracle
// contract). New batches add one `await import(...)` per URL below, or
// their own test/wpt-batch-<N>.test.mjs file.
await import('../harness/dom-wpt/dom-nodes-insertion-removing-steps-node-appendchild-three-scripts.test.mjs');
await import('../harness/dom-wpt/dom-nodes-insertion-removing-steps-node-appendchild-three-scripts-from-fragment.test.mjs');
await import('../harness/dom-wpt/dom-nodes-insertion-removing-steps-node-appendchild-script-and-iframe.test.mjs');
await import('../harness/dom-wpt/dom-nodes-insertion-removing-steps-node-appendchild-script-in-script.test.mjs');
await import('../harness/dom-wpt/dom-nodes-insertion-removing-steps-node-appendchild-text-in-script.test.mjs');
await import('../harness/dom-wpt/dom-nodes-insertion-removing-steps-node-appendchild-text-and-script-in-style.test.mjs');
await import('../harness/dom-wpt/dom-nodes-insertion-removing-steps-node-appendchild-script-and-style.test.mjs');
await import('../harness/dom-wpt/dom-nodes-insertion-removing-steps-node-appendchild-script-with-mutation-observer-takerecords.test.mjs');
