// Exact WPT variants whose only URL dependency is the shadow mode query.
export const SOURCE = 'dom/ranges/Range-in-shadow-after-the-shadow-removed.html';
export const BLOB = '54ea8aabeab7337e15fd51bfb121b7a73066d6b1';
export const VARIANTS = Object.freeze(['open','closed'].map(mode => `/${SOURCE}?mode=${mode}`));
export function isShadowQuery(file, variant) { return file === SOURCE && VARIANTS.includes(variant); }
export function allowedShadowRequest(file, variant, path, search) {
  return isShadowQuery(file, variant) && path === `/${SOURCE}` && search === new URL(variant, 'http://wpt.invalid').search;
}
