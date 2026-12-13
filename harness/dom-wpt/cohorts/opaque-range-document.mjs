// Synchronous OpaqueRange DOM and form-value fixtures. Geometry, focus,
// interaction, navigation and frame-dependent cases are not included.
export const OPAQUE_RANGE_CASES = Object.freeze([
  'dom/ranges/tentative/OpaqueRange-validation.html',
]);
export const CASES = Object.freeze(OPAQUE_RANGE_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed' }),
  reason:'Synchronous OpaqueRange authored-document fixture without interaction or layout.',
})));
