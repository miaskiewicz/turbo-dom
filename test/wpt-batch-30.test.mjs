// Hooks the per-URL batch-30 WPT-conformance gates under harness/dom-wpt/
// into `npm test`. Each import registers the sibling file's node:test
// subtests in this process (resource closure + baseline drift + oracle
// contract).
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-passive-mousewheel-event-listener-on-window.test.mjs');
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-passive-touchmove-event-listener-on-body.test.mjs');
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-passive-touchmove-event-listener-on-div.test.mjs');
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-passive-touchstart-event-listener-on-body.test.mjs');
await import('../harness/dom-wpt/dom-events-non-cancelable-when-passive-passive-wheel-event-listener-on-body.test.mjs');
await import('../harness/dom-wpt/dom-events-no-focus-events-at-clicking-editable-content-in-link.test.mjs');
await import('../harness/dom-wpt/dom-events-pointer-event-document-move.test.mjs');
await import('../harness/dom-wpt/dom-idlharness-window.test.mjs');
