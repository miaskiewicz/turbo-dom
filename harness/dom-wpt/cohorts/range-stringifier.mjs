// Synchronous authored HTML; only the default Window document is needed.
export const CASES = Object.freeze([Object.freeze({
  path: 'dom/ranges/Range-stringifier.html',
  support: Object.freeze({ npm: 'reviewed', browserEnv: 'unreviewed', chrome: 'reviewed' }),
  reason: 'Synchronous Range stringification with authored text nodes and no external helpers.',
}), Object.freeze({
  path: 'dom/ranges/Range-intersectsNode-shadow.html',
  support: Object.freeze({ npm: 'reviewed', browserEnv: 'unreviewed', chrome: 'reviewed' }),
  reason: 'Synchronous Range intersection check with one open shadow tree.',
})]);
