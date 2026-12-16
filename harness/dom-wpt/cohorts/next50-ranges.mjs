// Pinned DOM range candidates. Source review is separate from execution proof.
export const CASES=Object.freeze([]);
export const NEXT50_RANGE_BLOBS = Object.freeze({
  'dom/ranges/Range-cloneContents.html': '92d8c0f9d2e9a4259aa097b1cd8bad98bfea7d15',
  'dom/ranges/Range-deleteContents.html': '6f695ae7bf9bbfc834b3a4d986996da4332296bc',
  'dom/ranges/Range-extractContents-dynamic-end.html': '71fcc9d7a4072dda74efa29f131600fad4e74622',
  'dom/ranges/Range-extractContents.html': '88f8fa55f8652fc189b4205f83f0b413e4fb7503',
  'dom/ranges/Range-insertNode.html': 'b0a9d43f982dd621738d019cd881b02f02cd4a36',
  'dom/ranges/Range-mutations-dataChange.html': '3683e8bb9bb6d6d22fbc0c8cec613025bf705fbf',
  'dom/ranges/Range-mutations-replaceData.html': '55ddb146ea29c68c8c08c61ac8d8e49a64bca9e7',
  'dom/ranges/Range-selectNode.html': 'fe9b1f7860b1a297e1583e64242329d759d1dc41',
  'dom/ranges/Range-surroundContents.html': 'a656db0049145685f1a94c7836ce03512819464a',
});

// These use the existing common.js / Range-mutations.js classic-script shape.
export const NEXT50_RANGE_CLASSIC_BLOBS = Object.freeze(Object.fromEntries([
  'dom/ranges/Range-mutations-dataChange.html',
  'dom/ranges/Range-mutations-replaceData.html',
  'dom/ranges/Range-selectNode.html',
].map(path => [path, NEXT50_RANGE_BLOBS[path]])));

