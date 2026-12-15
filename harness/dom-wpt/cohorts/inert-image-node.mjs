import { createHash } from 'node:crypto';
// The removed-elements fixture replaces an img whose foo.jpg URL is absent
// in pinned WPT. Chrome must account for its real GET/404; npm/native image
// loading remains a separately declared provisional host limitation.
export const REMOVED_IMAGE_SOURCE = 'dom/nodes/ParentNode-querySelectorAll-removed-elements.html';
export const REMOVED_IMAGE_SHA = '312262f5497da7e53922e1e198196d80eb9a6fe2d4558ea2ae91e650e227b898';
export function removedImageSource(file, bytes) { return file === REMOVED_IMAGE_SOURCE && createHash('sha256').update(bytes).digest('hex') === REMOVED_IMAGE_SHA; }
// Element-children has four src-free img elements and detached namespace images.
export const INERT_IMAGE_SOURCE = 'dom/nodes/Element-children.html';
const SHA256 = '8befc891e2a7bae11865d5c44535f11c0fcd29e692d362db11c3d926062caa34';
export function inertImageSource(file, bytes) {
  return file === INERT_IMAGE_SOURCE && createHash('sha256').update(bytes).digest('hex') === SHA256;
}
export const CASES = Object.freeze([{
  path: INERT_IMAGE_SOURCE,
  support: {npm:'unreviewed', browserEnv:'reviewed', chrome:'reviewed'},
  reason:'Pinned synchronous authored fixture uses only inert img elements without resource URLs.',
}]);
