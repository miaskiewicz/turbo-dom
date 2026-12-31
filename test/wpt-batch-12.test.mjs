// Hooks the per-URL batch-12 WPT-conformance gates under harness/dom-wpt/
// into `npm test`. Each import registers the sibling file's node:test
// subtests in this process (resource closure + baseline drift + oracle
// contract). New batches add one `await import(...)` per URL below, or
// their own test/wpt-batch-<N>.test.mjs file.
await import('../harness/dom-wpt/dom-nodes-document-contenttype-contenttype-contenttype-jpg.test.mjs');
await import('../harness/dom-wpt/dom-nodes-document-contenttype-contenttype-contenttype-png.test.mjs');
await import('../harness/dom-wpt/dom-nodes-document-contenttype-contenttype-contenttype-txt.test.mjs');
await import('../harness/dom-wpt/dom-nodes-document-contenttype-contenttype-contenttype-xml.test.mjs');
await import('../harness/dom-wpt/dom-nodes-document-contenttype-contenttype-contenttype-mimeheader-01.test.mjs');
await import('../harness/dom-wpt/dom-nodes-document-contenttype-contenttype-contenttype-mimeheader-02.test.mjs');
await import('../harness/dom-wpt/dom-nodes-document-contenttype-contenttype-contenttype-mimeheader-03.test.mjs');
await import('../harness/dom-wpt/dom-nodes-document-createelementns.test.mjs');
