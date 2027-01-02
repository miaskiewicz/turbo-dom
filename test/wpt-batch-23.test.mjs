// Hooks the per-URL batch-23 WPT-conformance gates under harness/dom-wpt/
// into `npm test`. Each import registers the sibling file's node:test
// subtests in this process (resource closure + baseline drift + oracle
// contract). New batches add one `await import(...)` per URL below, or
// their own test/wpt-batch-<N>.test.mjs file.
await import('../harness/dom-wpt/dom-ranges-tentative-opaquerange-display-none.test.mjs');
await import('../harness/dom-wpt/dom-ranges-tentative-opaquerange-geometry-basic.test.mjs');
await import('../harness/dom-wpt/dom-ranges-tentative-opaquerange-geometry-complexity-and-visibility.test.mjs');
await import('../harness/dom-wpt/dom-ranges-tentative-opaquerange-geometry-multiline.test.mjs');
await import('../harness/dom-wpt/dom-ranges-tentative-opaquerange-geometry-mutations.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-crashtests-observable-takeuntil-toarray-any.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-idlharness.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-observable-constructor-any.test.mjs');
