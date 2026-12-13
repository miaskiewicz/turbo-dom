// Synchronous range cases registered on the load event. The npm adapter's load
// dispatch preserves all subtest identities against the pinned Chrome control.
export const RANGE_LOAD_NPM_CASES = Object.freeze([
  'dom/ranges/Range-cloneContents-in-ShadowRoot.html',
  'dom/ranges/Range-deleteContents-in-ShadowRoot.html',
  'dom/ranges/Range-extractContents-in-ShadowRoot.html',
  'dom/ranges/Range-cloneContents-around-shadow.html',
  'dom/ranges/Range-deleteContents-around-shadow.html',
  'dom/ranges/Range-extractContents-around-shadow.html',
]);
export const CASES = Object.freeze(RANGE_LOAD_NPM_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:'reviewed', browserEnv:'unreviewed', chrome:'unreviewed' }),
  reason:'Synchronous load-driven Range fixture; npm result identities checked against pinned Chrome.',
})));
