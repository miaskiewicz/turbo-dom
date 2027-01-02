// Hooks the per-URL batch-29 WPT-conformance gates under harness/dom-wpt/
// into `npm test`. Each import registers the sibling file's node:test
// subtests in this process (resource closure + baseline drift + oracle
// contract). New batches add one `await import(...)` per URL below, or
// their own test/wpt-batch-<N>.test.mjs file.
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-non-passive-touchstart-event-listener-on-div.test.mjs');
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-non-passive-touchstart-event-listener-on-document.test.mjs');
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-non-passive-touchstart-event-listener-on-root.test.mjs');
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-non-passive-touchstart-event-listener-on-window.test.mjs');
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-passive-mousewheel-event-listener-on-body.test.mjs');
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-passive-mousewheel-event-listener-on-div.test.mjs');
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-passive-mousewheel-event-listener-on-document.test.mjs');
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-passive-mousewheel-event-listener-on-root.test.mjs');
