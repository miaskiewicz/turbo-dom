import {NEXT50_RANGE_DOCUMENT_CASES} from '../next50-range-document-program.mjs';
// These run unchanged authored scripts against the preparsed document host.
export const CASES=Object.freeze(NEXT50_RANGE_DOCUMENT_CASES.map(path=>({path,
  support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'},
  reason:'Pinned synchronous authored document; npm preserves script boundaries in the Node main realm.',
})));
export const NEXT50_RANGE_BLOBS = Object.freeze({
  'dom/ranges/Range-mutations-dataChange.html': '3683e8bb9bb6d6d22fbc0c8cec613025bf705fbf',
  'dom/ranges/Range-mutations-replaceData.html': '55ddb146ea29c68c8c08c61ac8d8e49a64bca9e7',
  'dom/ranges/Range-selectNode.html': 'fe9b1f7860b1a297e1583e64242329d759d1dc41',
});

// These use the existing common.js / Range-mutations.js classic-script shape.
export const NEXT50_RANGE_CLASSIC_BLOBS = Object.freeze(Object.fromEntries([
  'dom/ranges/Range-mutations-dataChange.html',
  'dom/ranges/Range-mutations-replaceData.html',
  'dom/ranges/Range-selectNode.html',
].map(path => [path, NEXT50_RANGE_BLOBS[path]])));

