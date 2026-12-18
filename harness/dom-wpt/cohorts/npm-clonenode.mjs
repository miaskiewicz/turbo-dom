export const CLONE_NODE_SOURCE = 'dom/nodes/Node-cloneNode.html';
export const CLONE_NODE_SHA256 = '0789489cf7d5eac64925f8a0fe02c8a06827c08b189d165a362ea4f11d1de6cb';
export function validCloneNodeResources(file, resources) {
  return file !== CLONE_NODE_SOURCE || (resources[file] === CLONE_NODE_SHA256
    && resources['resources/testharness.js'] === '7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa'
    && resources['resources/testharnessreport.js'] === '3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'
    && Object.keys(resources).length === 3);
}

// Synchronous detached-node clone checks; resource elements are never attached or given URLs.
export const CASES = Object.freeze([Object.freeze({
  path: CLONE_NODE_SOURCE,
  support: Object.freeze({ npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed' }),
  reason: 'Synchronous detached clone and constructor checks; no browsing context or resource request.',
})]);
