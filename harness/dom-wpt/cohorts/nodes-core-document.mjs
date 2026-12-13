// Reviewed synchronous node/Document/DOMImplementation fixtures. Each test
// script runs after its required authored markup; helpers use no async, frames,
// fetch or parser-time operations. Product failures still need Chrome controls.
export const NODE_CORE_DOCUMENT_CASES = Object.freeze([
  'dom/nodes/Attr-prefix.html',
  'dom/nodes/CharacterData-remove.html',
  'dom/nodes/Document-constructor.html',
  'dom/nodes/Document-createAttribute.html',
  'dom/nodes/Document-createCDATASection.html',
  'dom/nodes/Document-createComment.html',
  'dom/nodes/Document-createProcessingInstruction.html',
  'dom/nodes/Document-createTextNode.html',
  'dom/nodes/Document-createTreeWalker.html',
  'dom/nodes/Document-doctype.html',
  'dom/nodes/Document-implementation.html',
  'dom/nodes/DocumentType-literal.html',
  'dom/nodes/DocumentType-remove.html',
  'dom/nodes/DOMImplementation-createDocument.html',
  'dom/nodes/DOMImplementation-createDocumentType.html',
  'dom/nodes/DOMImplementation-createHTMLDocument.html',
  'dom/nodes/DOMImplementation-hasFeature.html',
]);
export const CASES = Object.freeze(NODE_CORE_DOCUMENT_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:'unreviewed', browserEnv:'reviewed', chrome:'reviewed' }),
  reason:'Synchronous authored node fixture with local helpers; browser-env needs the document probe. Compare exact subtests and realm behavior with Chrome.',
})));
