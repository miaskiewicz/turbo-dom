        // Hooks the per-URL batch-25 WPT-conformance gates under harness/dom-wpt/
        // into `npm test`. Each import registers the sibling file's node:test
        // subtests in this process (resource closure + baseline drift + oracle
        // contract). New batches add one `await import(...)` per URL below, or
        // their own test/wpt-batch-<N>.test.mjs file.
        await import('../harness/dom-wpt/dom-observable-tentative-observable-inspect-any.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-observable-map-window.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-observable-takeuntil-any.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-observable-takeuntil-window.test.mjs');
await import('../harness/dom-wpt/dom-events-event-dispatch-on-disabled-elements.test.mjs');
await import('../harness/dom-wpt/dom-events-event-dispatch-redispatch.test.mjs');
await import('../harness/dom-wpt/dom-events-click-on-absolute-pseudo.test.mjs');
await import('../harness/dom-wpt/dom-events-focus-event-document-move.test.mjs');
