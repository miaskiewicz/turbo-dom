// Synchronous detached-node clone checks; resource elements are never attached or given URLs.
export const CASES = Object.freeze([Object.freeze({
  path: 'dom/nodes/Node-cloneNode.html',
  support: Object.freeze({ npm:'reviewed', browserEnv:'unreviewed', chrome:'reviewed' }),
  reason: 'Synchronous detached clone and constructor checks; no browsing context or resource request.',
})]);
