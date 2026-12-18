// Synchronous detached-node cases using the exact ChildNode helper.
export const CASES = Object.freeze([
  'dom/nodes/DocumentType-remove.html',
  'dom/nodes/CharacterData-remove.html',
].map(path => Object.freeze({
  path,
  support: Object.freeze({ npm: 'reviewed', browserEnv: 'unreviewed', chrome: 'reviewed' }),
  reason: 'Synchronous removal from detached nodes; source and helper are pinned.',
})));
