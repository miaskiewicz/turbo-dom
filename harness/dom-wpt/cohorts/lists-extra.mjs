// Reviewed synchronous authored-document fixtures.
export const LISTS_DOCUMENT_CASES = Object.freeze([
  'dom/attributes-are-nodes.html',
  'dom/historical.html',
  'dom/lists/DOMTokenList-coverage-for-attributes.html',
  'dom/lists/DOMTokenList-Iterable.html',
  'dom/lists/DOMTokenList-iteration.html',
  'dom/lists/DOMTokenList-stringifier.html',
  'dom/lists/DOMTokenList-value.html',
]);
export const CASES = Object.freeze(LISTS_DOCUMENT_CASES.map(path => ({
  path,
  support: {npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed'},
  reason:'Synchronous authored document; test callbacks inspect DOM or create detached nodes.',
})));
