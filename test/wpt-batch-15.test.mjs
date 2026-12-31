// Hooks the per-URL batch-15 WPT-conformance gates under harness/dom-wpt/
// into `npm test`. Each import registers the sibling file's node:test
// subtests in this process (resource closure + baseline drift + oracle
// contract).
await import('../harness/dom-wpt/dom-nodes-domimplementation-createdocument-with-null-browsing-context-crash.test.mjs');
await import('../harness/dom-wpt/dom-nodes-domimplementation-createhtmldocument-with-null-browsing-context-crash.test.mjs');
await import('../harness/dom-wpt/dom-nodes-mutationobserver-nested-crash.test.mjs');
await import('../harness/dom-wpt/dom-nodes-node-clonenode-on-inactive-document-crash.test.mjs');
await import('../harness/dom-wpt/dom-nodes-insertbefore-iframe-crash.test.mjs');
await import('../harness/dom-wpt/dom-nodes-node-appendchild-crash.test.mjs');
await import('../harness/dom-wpt/dom-nodes-remove-and-adopt-thcrash.test.mjs');
await import('../harness/dom-wpt/dom-nodes-replacewith-document-element-crash.test.mjs');
