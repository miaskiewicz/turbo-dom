import { gitBlobHash } from '../generated-window.mjs';

// Only this fixture uses newHTMLDocument and HTML5_INPUT_TYPES from this
// helper. Its other frame/async helpers are defined but never invoked.
export const SOURCE = 'dom/ranges/tentative/OpaqueRange-unsupported-elements.html';
export const SOURCE_BLOB = '49c93be44d607c4345f4ebdb151f057a669d871e';
export const HELPER = 'html/resources/common.js';
export const HELPER_BLOB = 'a1822115fe5fda22c6165cf0e467d12abf71ae76';
export function isReviewedSource(file, source) {
  return file === SOURCE && gitBlobHash(source) === SOURCE_BLOB;
}
export function isReviewedHelper(file, source, helper, helperSource, variant = `/${file}`) {
  return isReviewedSource(file, source) && variant === `/${SOURCE}` && helper === HELPER && gitBlobHash(helperSource) === HELPER_BLOB;
}
export const CASES = Object.freeze([Object.freeze({
  path:SOURCE,
  support:Object.freeze({npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'}),
  reason:'Exact synchronous fixture and exact helper blob; helper frame/async functions are unused.',
})]);
