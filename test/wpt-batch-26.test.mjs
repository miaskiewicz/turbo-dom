// Hooks the per-URL batch-26 WPT-conformance gates under harness/dom-wpt/
// into `npm test`. Each import registers the sibling file's node:test
// subtests in this process (selection + Chrome 158 agreement and host-gap
// baseline sealed).
await import('../harness/dom-wpt/dom-events-handler-count-document.test.mjs');
await import('../harness/dom-wpt/dom-events-handler-count-element.test.mjs');
await import('../harness/dom-wpt/dom-events-handler-count-window.test.mjs');
await import('../harness/dom-wpt/dom-nodes-insertion-removing-steps-change-event-window.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-active-style-update.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-pointer-events.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-role-updates-after-move.test.mjs');
await import('../harness/dom-wpt/dom-nodes-movebefore-selection-preserve.test.mjs');
