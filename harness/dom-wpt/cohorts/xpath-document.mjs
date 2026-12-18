// Reviewed synchronous DOM XPath fixtures. WPT harness and helpers load before
// the test script; authored DOM is parsed before the browser-env probe executes.
// This review does not certify XPath implementation behavior or exception parity.
export const XPATH_DOCUMENT_CASES = Object.freeze([
  'domxpath/absolute-location-path-attribute-context.html',
  'domxpath/booleans.html',
  'domxpath/document.tentative.html',
  'domxpath/elements-are-parents-of-their-attributes.html',
  'domxpath/evaluator-constructor.html',
  'domxpath/fn-concat.html',
  'domxpath/fn-contains.html',
  'domxpath/fn-normalize-space.html',
  'domxpath/fn-starts-with.html',
  'domxpath/fn-substring-after.html',
  'domxpath/fn-substring-before.html',
  'domxpath/fn-substring.html',
  'domxpath/fn-translate.html',
  'domxpath/node-set-tree-order.html',
  'domxpath/numbers.html',
  'domxpath/result-iterateNext.html',
  'domxpath/text-html-attributes.html',
  'domxpath/text-html-elements.html',
  'domxpath/xpath-shadow-dom.html',
]);
export const CASES = Object.freeze(XPATH_DOCUMENT_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:'unreviewed', browserEnv:'reviewed', chrome:'unreviewed' }),
  reason:'Synchronous authored-DOM XPath fixture; document worker required. Compare complete subtest identities against Chrome.',
})));
