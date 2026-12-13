// Reviewed CSS Selectors testharness fixtures using DOM query APIs only.
// This is a separate CSS suite, never part of the DOM Standard denominator.
// Style, computed layout, async events, reftests and host features remain out.
const AUTHORED = [
  'css/selectors/query/query-is.html',
  'css/selectors/query/query-where.html',
  'css/selectors/nth-child-large-negative-b-no-overflow.html',
  'css/selectors/class-prefix-selector-queryselector.tentative.html',
];

export const CASES = Object.freeze([
  ...AUTHORED.map(path => Object.freeze({
    path,
    support: Object.freeze({ npm: 'reviewed', browserEnv: 'reviewed', chrome: 'reviewed' }),
    reason: 'Synchronous DOM selector API assertions; browser-env requires the authored-document probe. Tentative features still require a passing Chrome control.',
  })),
  Object.freeze({
    path: 'css/selectors/has-matches-to-uninserted-elements.html',
    support: Object.freeze({ npm: 'reviewed', browserEnv: 'reviewed', chrome: 'reviewed' }),
    reason: 'Synchronous Element.matches assertions construct detached elements; no rendered layout is used.',
  }),
]);
