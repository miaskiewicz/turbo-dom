// Hooks the per-URL batch-13 WPT-conformance gates under harness/dom-wpt/
// into `npm test`. Each import registers the sibling file's node:test
// subtests in this process (resource closure + baseline drift + oracle
// contract). New batches add one `await import(...)` per URL below, or
// their own test/wpt-batch-<N>.test.mjs file.
await import('../harness/dom-wpt/dom-nodes-element-getelementsbytagname-change-document-htmlness.test.mjs');
await import('../harness/dom-wpt/dom-nodes-mutationobserver-cross-realm-callback-report-exception.test.mjs');
await import('../harness/dom-wpt/dom-nodes-node-clonenode-external-stylesheet-no-bc-sub.test.mjs');
await import('../harness/dom-wpt/dom-nodes-attach-shadow-realm-after-adoption.test.mjs');
await import('../harness/dom-wpt/dom-nodes-attr-realm-preserved-across-adoption.test.mjs');
await import('../harness/dom-wpt/dom-nodes-create-element-realm-after-adoption.test.mjs');
await import('../harness/dom-wpt/dom-nodes-getelementsbyclassname-31.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-iframe-document-preserve-window.test.mjs');
