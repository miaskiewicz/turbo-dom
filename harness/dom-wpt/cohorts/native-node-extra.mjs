// Synchronous authored node fixtures reviewed for the native document host.
export const NATIVE_NODE_EXTRA = Object.freeze([
  'dom/xpath-result-single-node-value-nullable.html',
  'dom/nodes/DOMImplementation-createHTMLDocument.html',
  'dom/nodes/DOMImplementation-createDocument.html',
  'dom/nodes/case.html',
  'dom/nodes/DOMImplementation-createDocumentType.html',
  'dom/nodes/name-validation.html',
  'dom/nodes/Node-baseURI.html',
  'dom/nodes/Node-replaceChild.html',
]);
export const CASES = Object.freeze(NATIVE_NODE_EXTRA.map(path => ({
  path,
  support: {npm:'unreviewed', browserEnv:'reviewed', chrome:'reviewed'},
  reason:'Synchronous authored DOM with local testharness and helper scripts; runtime outcomes retain failures.',
})));
