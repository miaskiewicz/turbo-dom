// Synchronous takeRecords checks. Observer callbacks are never the test oracle.
export const OBSERVER_DOCUMENT_CASES = Object.freeze([
  'dom/nodes/MutationObserver-overlapping-registrations.html',
]);
export const CASES = Object.freeze(OBSERVER_DOCUMENT_CASES.map(path => ({
  path,
  support: {npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed'},
  reason:'Synchronous detached-node mutations inspect takeRecords before callbacks; each observer is disconnected.',
})));
