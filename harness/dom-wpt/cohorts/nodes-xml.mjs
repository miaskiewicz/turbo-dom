// Authored XML/XHTML node fixtures reviewed for the real Chrome document host.
// These files use synchronous testharness tests and only tracked local scripts.
// The two XML processors are not emulated by the HTML document adapters.
export const NODE_XML_CHROME_CASES = Object.freeze([
  'dom/nodes/Attr-prefix-xhtml.xhtml',
  'dom/nodes/Comment-in-doctype.xhtml',
  'dom/nodes/Document-constructor-xml.xml',
  'dom/nodes/Document-createCDATASection-xhtml.xhtml',
  'dom/nodes/Document-createProcessingInstruction-xhtml.xhtml',
  'dom/nodes/Element-childElement-null-xhtml.xhtml',
  'dom/nodes/Element-childElementCount-dynamic-add-xhtml.xhtml',
  'dom/nodes/Element-childElementCount-dynamic-remove-xhtml.xhtml',
  'dom/nodes/Element-childElementCount-nochild-xhtml.xhtml',
  'dom/nodes/Element-childElementCount-xhtml.xhtml',
  'dom/nodes/Element-firstElementChild-namespace-xhtml.xhtml',
  'dom/nodes/Element-firstElementChild-xhtml.xhtml',
  'dom/nodes/Element-lastElementChild-xhtml.xhtml',
  'dom/nodes/Element-nextElementSibling-xhtml.xhtml',
  'dom/nodes/Element-previousElementSibling-xhtml.xhtml',
  'dom/nodes/Element-siblingElement-null-xhtml.xhtml',
  'dom/nodes/Node-contains-xml.xml',
  'dom/nodes/Node-lookupPrefix.xhtml',
  'dom/nodes/Node-nodeName-xhtml.xhtml',
  'dom/nodes/ProcessingInstruction-in-doctype.xhtml',
  'dom/nodes/ProcessingInstruction-literal-1.xhtml',
]);
export const CASES = Object.freeze(NODE_XML_CHROME_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:'unsupported', browserEnv:'unsupported', chrome:'reviewed' }),
  reason:'Chrome receives the original XML bytes and MIME type. Existing npm and browser-env document hosts parse HTML and cannot model this XML document.',
})));
