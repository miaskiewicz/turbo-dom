// Exact fixtures inspect DOM behavior after XML parsing. They do not
// exercise general DTD processing or entity expansion.
export const XML_CONTAINS_SOURCE='dom/nodes/Node-contains-xml.xml';
export const XML_PARSER_SHA256='d00e2ba27ed7d6ac961d03ff14d6b8c0eb5bf063ed2c996c22c6df06ac121423';
export const XML_DEPENDENCY_SHA256=Object.freeze({
  ed5:'ea350479ab6f6553c0c3395c30ec440fb39821f6902081939831ddf1b5e8fd0f',
  ed2:'461d5c71cc6076dc16aebbfd2d3c506481df5a74f43631d82372a6ffdc239d69',
  xmlns:'ff14ffa3a2cdfdd1b6077c4a8443dc949f53d5bb56de5ed89d4dbc5d9fdf08f7',
});
export const NPM_XML_HELPERS=Object.freeze({
 'dom/nodes/Attr-prefix-xhtml.xhtml':Object.freeze({path:'dom/nodes/attributes.js',sha256:'9a84bd003ff5e9ef28fc8df7183a4e59cc4227ff1281f90f3d8b7222e314bfdf'}),
 'dom/nodes/Document-createCDATASection-xhtml.xhtml':Object.freeze({path:'dom/nodes/Document-createComment-createTextNode.js',sha256:'5debcf101d2ac1078017de05437ed1f6201148686b827f7982eb6a72cd124167'}),
 'dom/nodes/Document-createProcessingInstruction-xhtml.xhtml':Object.freeze({path:'dom/nodes/Document-createProcessingInstruction.js',sha256:'6fa1cd8c8cf172ff86e130138b8be634d54c53c53bce3bd7135b542007279a65'}),
});
export const NPM_XML_CASES=Object.freeze([
 'dom/nodes/Element-childElementCount-dynamic-add-svg.svg',
 'dom/nodes/Element-childElementCount-dynamic-remove-svg.svg',
 'dom/nodes/Element-firstElementChild-namespace-svg.svg',
 'dom/nodes/Node-lookupPrefix.xhtml',
 'dom/nodes/ProcessingInstruction-literal-1.xhtml',
 'dom/nodes/Attr-prefix-xhtml.xhtml',
 'dom/nodes/getElementsByClassName-11.xml',
 'dom/nodes/ParentNode-querySelector-multiple-attributes-xml.xhtml',
 'dom/nodes/ParentNode-querySelector-scope-numeric-id.xhtml',
 'dom/nodes/ParentNode-querySelector-underscore-local-name.xhtml',
 'dom/nodes/Node-contains-xml.xml',
 'dom/nodes/Node-nodeName-xhtml.xhtml',
 'dom/nodes/Document-getElementsByTagName-xhtml.xhtml',
 'dom/nodes/Document-constructor-xml.xml',
 'dom/nodes/getElementsByClassName-10.xml',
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
]);
export const CASES=Object.freeze(NPM_XML_CASES.map(path=>({path,support:{npm:'unreviewed',browserEnv:'unreviewed',chrome:'unreviewed'},reason:'Exact XML fixture uses DOM operations after parsing.',variants:[{url:'/'+path,support:{npm:'reviewed',browserEnv:'unreviewed',chrome:'unreviewed'},reason:'npm uses a bounded preparsed saxes XML host; outcomes remain provisional.'}]})));
