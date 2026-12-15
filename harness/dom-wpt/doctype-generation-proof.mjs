// The pinned outer test can pass after its nested-test generator is skipped.
export const DOCTYPE_GENERATION_SOURCE='dom/nodes/DOMImplementation-createDocumentType.html';
export const DOCTYPE_PROOF_MODEL='guarded-doctype-generation-and-captured-assertion-v1';
export const DOCTYPE_PROOF_EVIDENCE=Object.freeze({model:DOCTYPE_PROOF_MODEL,source:'exact-transformed',guard:'generation-count',assertion:'captured-wpt-failure',output:'suppressed'});
export const validDoctypeEvidence=host=>!!host&&Object.entries(DOCTYPE_PROOF_EVIDENCE).every(([key,value])=>host[key]===value);
const pinned=Object.freeze({
 [DOCTYPE_GENERATION_SOURCE]:'291e775adc4ad5e93701c5f576ed4ce7eb71a434926dc4caddad4269e7f72a98',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export const validDoctypeResources=resources=>!!resources&&Object.keys(resources).length===3&&Object.entries(pinned).every(([name,hash])=>resources[name]===hash);
const original='  tests.forEach(function(t) {\n    var qualifiedName = t[0], publicId = t[1], systemId = t[2], expected = t[3]\n    test(function() {\n      if (expected) {\n        assert_throws_dom(expected, function() {\n          document.implementation.createDocumentType(qualifiedName, publicId, systemId)\n        })\n      } else {\n        doTest(document, qualifiedName, publicId, systemId);\n        doTest(doc, qualifiedName, publicId, systemId);\n      }\n    }, "createDocumentType(" + format_value(qualifiedName) + ", " + format_value(publicId) + ", " + format_value(systemId) + ") should " +\n       (expected ? "throw " + expected : "work"));\n  });';
const guarded='  let __wptDoctypeCount = 0;\n  tests.forEach(function(t) {\n    __wptDoctypeCount++;\n    var qualifiedName = t[0], publicId = t[1], systemId = t[2], expected = t[3]\n    test(function() {\n      if (expected) {\n        assert_throws_dom(expected, function() {\n          document.implementation.createDocumentType(qualifiedName, publicId, systemId)\n        })\n      } else {\n        doTest(document, qualifiedName, publicId, systemId);\n        doTest(doc, qualifiedName, publicId, systemId);\n      }\n    }, "createDocumentType(" + format_value(qualifiedName) + ", " + format_value(publicId) + ", " + format_value(systemId) + ") should " +\n       (expected ? "throw " + expected : "work"));\n  });\n  assert_equals(__wptDoctypeCount, 81, \'doctype generation count guard\');';
export function guardDoctypeScript(script) {
 const first=script.indexOf(original);if(first<0||script.indexOf(original,first+1)>=0)throw Error('createDocumentType generator shape changed');
 return script.slice(0,first)+guarded+script.slice(first+original.length);
}
export const DOCTYPE_SENTINEL=`test(function(){assert_equals(1,2,'doctype assertion sentinel')},'__wpt_doctype_sentinel__')`;
export function consumeDoctypeSentinel(results,before) {
 if(results.length!==before+1)return false;
 const row=results[before];
 if(row.name!=='__wpt_doctype_sentinel__'||row.status!==1||row.message!=='assert_equals: doctype assertion sentinel expected 2 but got 1')return false;
 results.splice(before,1);return true;
}
