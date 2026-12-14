// Synchronous generated Window fixtures. Worker and query variants are not approved.
export const CASES = Object.freeze([
  {
    path: 'dom/nodes/Document-cloneNode-base-url-xml.window.js',
    support: { npm:'unreviewed', browserEnv:'reviewed', chrome:'reviewed' },
    reason: 'Synchronous DOMParser clone checks use the same authored XML and absolute base URL; preserve Chrome failures.',
  },
  {
    path: 'dom/nodes/Document-createEvent-touchevent.window.js',
    support: { npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed' },
    reason: 'Feature-dependent check: npm touch exposure is recorded and remains provisional; Chrome/native lack ontouchstart.',
  },
  ...[
    'dom/nodes/insertion-removing-steps/blur-event.window.js',
    'dom/nodes/insertion-removing-steps/script-does-not-run-on-child-removal.window.js',
    'dom/nodes/Node-appendChild-cereactions-vs-script.window.js',
    'dom/nodes/Node-cloneNode-document-allow-declarative-shadow-roots.window.js',
    'dom/nodes/MutationObserver-callback-order.window.js',
    'dom/nodes/MutationObserver-transient-registered-observers.window.js',
    'dom/nodes/moveBefore/mutation-observer-moved-subtree.window.js',
  ].map(path => ({
    path,
    support: { npm:'unreviewed', browserEnv:'unreviewed', chrome:'reviewed' },
    reason: 'Chrome executes the real focus, script, parser or asynchronous observer behavior. Native host equivalence is not yet reviewed.',
  })),
]);
