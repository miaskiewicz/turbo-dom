import {validNativeLoadData} from './native-load-proof.mjs';
// Exact WPT variants whose only URL dependency is the shadow mode query.
export const SOURCE = 'dom/ranges/Range-in-shadow-after-the-shadow-removed.html';
export const BLOB = '54ea8aabeab7337e15fd51bfb121b7a73066d6b1';
export const VARIANTS = Object.freeze(['open','closed'].map(mode => `/${SOURCE}?mode=${mode}`));
export function isShadowQuery(file, variant) { return file === SOURCE && VARIANTS.includes(variant); }
export function allowedShadowRequest(file, variant, path, search) {
  return isShadowQuery(file, variant) && path === `/${SOURCE}` && search === new URL(variant, 'http://wpt.invalid').search;
}

// Native query results require explicit proof of the synthetic location model.
export function validShadowQueryEvidence(engine,row) {
  return engine !== 'browserEnv' || row.file !== SOURCE || (isShadowQuery(row.file,row.variant) && row.queryHost?.model === 'synthetic-location-search' && row.queryHost?.variant === row.variant && validNativeLoadData(row.queryHost));
}
