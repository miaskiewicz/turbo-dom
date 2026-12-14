import { createHash } from 'node:crypto';
// The pinned fixture has four bare img elements without resource URLs. The
// inline script creates two detached, non-HTML namespace img elements.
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
