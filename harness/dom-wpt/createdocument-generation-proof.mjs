// Pinned case callbacks and delivered WPT rows must both be present.
export const CREATEDOC_GENERATION_SOURCE='dom/nodes/DOMImplementation-createDocument.html';
export const CREATEDOC_PROOF_MODEL='guarded-createdocument-generation-and-captured-assertion-v1';
export const CREATEDOC_PROOF_EVIDENCE=Object.freeze({model:CREATEDOC_PROOF_MODEL,source:'exact-transformed',guard:'generation-count',assertion:'captured-wpt-failure',output:'suppressed'});
export const validCreatedocEvidence=host=>!!host&&Object.entries(CREATEDOC_PROOF_EVIDENCE).every(([key,value])=>host[key]===value);
const pinned=Object.freeze({
 [CREATEDOC_GENERATION_SOURCE]:'fe6561433c7e7d748c2c5df2ffe2c07f52740158d931ebf9c1e9808f53813916',
 'dom/nodes/Document-createElementNS.js':'afe9bf9bc08be2a708b029c3b943375e6306a915616bfb97b9d79838f0ac9b80',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export const validCreatedocResources=resources=>!!resources&&Object.keys(resources).length===4&&Object.entries(pinned).every(([name,hash])=>resources[name]===hash);
export function guardCreatedocScript(script) {
 const start='  tests.forEach(function(t, i) {';
 const end='  })\n})\n\ntest(function() {\n  assert_throws_js(TypeError, function() {';
 for(const marker of [start,end]) { const first=script.indexOf(marker);if(first<0||script.indexOf(marker,first+1)>=0)throw Error('createDocument generator shape changed'); }
 return script.replace(start,'  let __wptCreatedocCount = 0;\n'+start+'\n    __wptCreatedocCount++;').replace(end,'  })\n  assert_equals(__wptCreatedocCount, 214, \'createDocument generation count guard\');\n})\n\ntest(function() {\n  assert_throws_js(TypeError, function() {');
}
export const CREATEDOC_SENTINEL=`test(function(){assert_equals(1,2,'createDocument assertion sentinel')},'__wpt_createdoc_sentinel__')`;
export function consumeCreatedocSentinel(results,before) {
 if(results.length!==before+1)return false;
 const row=results[before];
 if(row.name!=='__wpt_createdoc_sentinel__'||row.status!==1||row.message!=='assert_equals: createDocument assertion sentinel expected 2 but got 1')return false;
 results.splice(before,1);return true;
}
