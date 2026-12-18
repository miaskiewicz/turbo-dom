// Synchronous shadow Range fixtures; tests register only during window load.
export const RANGE_SHADOW_TENTATIVE_CASES = Object.freeze([
  'dom/ranges/Range-cloneContents-around-shadow.tentative.html',
  'dom/ranges/Range-deleteContents-around-shadow.tentative.html',
  'dom/ranges/Range-extractContents-around-shadow.tentative.html',
]);
export const CASES = Object.freeze(RANGE_SHADOW_TENTATIVE_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed' }),
  reason:'Synchronous load-driven Range and shadow fixture.',
})));
