// Exact fixtures inspect element relationships after XML parsing. They do not
// inspect namespace declaration attributes or exercise DTD/parser behavior.
export const XML_PARSER_SHA256='d00e2ba27ed7d6ac961d03ff14d6b8c0eb5bf063ed2c996c22c6df06ac121423';
export const XML_DEPENDENCY_SHA256=Object.freeze({
  ed5:'ea350479ab6f6553c0c3395c30ec440fb39821f6902081939831ddf1b5e8fd0f',
  ed2:'461d5c71cc6076dc16aebbfd2d3c506481df5a74f43631d82372a6ffdc239d69',
  xmlns:'ff14ffa3a2cdfdd1b6077c4a8443dc949f53d5bb56de5ed89d4dbc5d9fdf08f7',
});
export const NPM_XML_CASES=Object.freeze([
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
export const CASES=Object.freeze(NPM_XML_CASES.map(path=>({path,support:{npm:'unreviewed',browserEnv:'unreviewed',chrome:'unreviewed'},reason:'Exact XML fixture uses DOM relationships after parsing.',variants:[{url:'/'+path,support:{npm:'reviewed',browserEnv:'unreviewed',chrome:'unreviewed'},reason:'npm uses a bounded preparsed saxes XML host; outcomes remain provisional.'}]})));
