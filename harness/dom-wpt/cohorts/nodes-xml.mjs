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
// These fixtures execute synchronous tests after the authored nodes are parsed.
export const NODE_XML_BROWSER_ENV_BLOBS = Object.freeze({
  'dom/nodes/Document-constructor-xml.xml':'d359d697f6064ddfaa6d8a79b5731b50f99205ac0ced47d4a932ef290b667d8d',
  'dom/nodes/Node-contains-xml.xml':'1be8b5ef677e2c4cc86dec63faaca7796e9da7ebf477144db635673406577b71',
  'dom/nodes/Element-childElement-null-xhtml.xhtml':'75947f00b728c66976aed11d807444a9b451b8b549bec2b59514bff2234c4f11',
  'dom/nodes/Element-childElementCount-dynamic-add-xhtml.xhtml':'21d63ae84a54c7c4a860af65f6bf5c49aaab9026ec3f0938be8588746d804da3',
  'dom/nodes/Element-childElementCount-dynamic-remove-xhtml.xhtml':'238c6096758c3ae02fa02f1ed667d64768ab006dfbda16e2f6239674e1201476',
  'dom/nodes/Element-childElementCount-nochild-xhtml.xhtml':'9d4f84de0eaf5c90e972d48783d04166278a5e288742caf609d5837d69a288bd',
  'dom/nodes/Element-childElementCount-xhtml.xhtml':'f3c2d75a70fc4879748b6c19defeaaba4ac6e50f1781e0ee896bb17d4ab9e2c6',
  'dom/nodes/Element-firstElementChild-namespace-xhtml.xhtml':'14416e952a9604231256a61d5f372b020ad915106b9957e5869eebb67bc9d22e',
  'dom/nodes/Element-firstElementChild-xhtml.xhtml':'555eed1b0d9a36537e2d2a2f1526f484024c3f1e8d62d0944f4ff14ba2175c1d',
  'dom/nodes/Element-lastElementChild-xhtml.xhtml':'9879c6a4d11ae647551ae156ffed00d55c674808f53cc9b82bfeaf8fda3fdf94',
  'dom/nodes/Element-nextElementSibling-xhtml.xhtml':'ed716208b9b588a0ad204f16885738d6d5d6b37fa77ebb5a9775fc6952a67aa9',
  'dom/nodes/Element-previousElementSibling-xhtml.xhtml':'c9b39e58f94fe7ae4f6fd470a8c2386efcaf438afa18e46f441e02a3403eb2d2',
  'dom/nodes/Element-siblingElement-null-xhtml.xhtml':'2650707b52ce6070d7cd43e0fee245a083e0df990029a8bf99beed0fcc14b482',
});
export const NODE_XML_BROWSER_ENV_CASES = Object.freeze(Object.keys(NODE_XML_BROWSER_ENV_BLOBS));
export const CASES = Object.freeze(NODE_XML_CHROME_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:'unsupported', browserEnv:NODE_XML_BROWSER_ENV_CASES.includes(path)?'reviewed':'unsupported', chrome:'reviewed' }),
  reason:'Chrome receives original XML bytes and MIME. Browser-env supports only the reviewed synchronous fixtures in its XML window host; npm remains unsupported.',
})));
