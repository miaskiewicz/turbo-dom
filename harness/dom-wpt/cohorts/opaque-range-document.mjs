// Synchronous OpaqueRange DOM and form-value fixtures. Geometry, user focus,
// interaction, navigation and frame-dependent cases are not included.
export const OPAQUE_HEADLESS_OUTPUT_CASES = Object.freeze([
  'dom/ranges/tentative/OpaqueRange-disconnect.html',
  'dom/ranges/tentative/OpaqueRange-programmatic-updates.html',
  'dom/ranges/tentative/OpaqueRange-auto-disconnect.html',
  'dom/ranges/tentative/OpaqueRange-basic.html',
  'dom/ranges/tentative/OpaqueRange-range-updates.html',
  'dom/ranges/tentative/OpaqueRange-supported-elements.html',
]);
export const OPAQUE_RANGE_CASES = Object.freeze([
  ...OPAQUE_HEADLESS_OUTPUT_CASES,
  'dom/ranges/tentative/OpaqueRange-validation.html',
]);
const NPM_CHROME_ONLY = new Set([
  'dom/ranges/tentative/OpaqueRange-disconnect.html',
  'dom/ranges/tentative/OpaqueRange-programmatic-updates.html',
]);
export const OPAQUE_BROWSER_ENV_CASES = Object.freeze(OPAQUE_RANGE_CASES.filter(path => !NPM_CHROME_ONLY.has(path)));
export const CASES = Object.freeze(OPAQUE_RANGE_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:'reviewed', browserEnv:NPM_CHROME_ONLY.has(path) ? 'unreviewed' : 'reviewed', chrome:'reviewed' }),
  reason:'Synchronous OpaqueRange authored-document fixture without user interaction or layout.',
})));
