        // Hooks the per-URL batch-24 WPT-conformance gates under harness/dom-wpt/
        // into `npm test`. Each import registers the sibling file's node:test
        // subtests in this process (resource closure + baseline drift + oracle
        // contract). New batches add one `await import(...)` per URL below, or
        // their own test/wpt-batch-<N>.test.mjs file.
        await import('../harness/dom-wpt/dom-observable-tentative-observable-constructor-window.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-observable-event-target-incumbent.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-observable-event-target-window-realm-window.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-observable-finally-any.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-observable-foreach-any.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-observable-foreach-window.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-observable-from-iterable-abort-incumbent.test.mjs');
await import('../harness/dom-wpt/dom-observable-tentative-observable-from-any.test.mjs');
