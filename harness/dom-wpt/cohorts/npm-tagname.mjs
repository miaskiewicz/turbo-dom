export const NPM_TAGNAME = 'dom/nodes/Element-tagName.html';
export function hasReviewedTagNameHost(file, env) {
  return file !== NPM_TAGNAME || (typeof env.window.DOMParser === 'function' && env.globalKeys.includes('DOMParser'));
}
export const CASES = Object.freeze([]);
