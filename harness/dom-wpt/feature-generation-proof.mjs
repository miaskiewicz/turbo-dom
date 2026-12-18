// The pinned outer test can pass after its nested-test generator is skipped.
export const FEATURE_GENERATION_SOURCE='dom/nodes/DOMImplementation-hasFeature.html';
export const FEATURE_PROOF_MODEL='guarded-feature-generation-and-captured-assertion-v1';
export const FEATURE_PROOF_EVIDENCE=Object.freeze({model:FEATURE_PROOF_MODEL,source:'exact-transformed',guard:'generation-count',assertion:'captured-wpt-failure',output:'suppressed'});
export const validFeatureEvidence=host=>!!host&&Object.entries(FEATURE_PROOF_EVIDENCE).every(([key,value])=>host[key]===value);
const pinned=Object.freeze({
 [FEATURE_GENERATION_SOURCE]:'bbe847d9b16b9b7fed80477d532ea9fbb02d61b9b7156bae067953e1c2dfb3d4',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export const validFeatureResources=resources=>!!resources&&Object.keys(resources).length===3&&Object.entries(pinned).every(([name,hash])=>resources[name]===hash);
const original=`  tests.forEach(function(data) {
    test(function() {
      assert_equals(document.implementation.hasFeature
                    .apply(document.implementation, data), true)
    }, "hasFeature(" + data.map(format_value).join(", ") + ")")
  })`;
const guarded=`  let __wptFeatureCount = 0;
  tests.forEach(function(data) {
    __wptFeatureCount++;
    test(function() {
      assert_equals(document.implementation.hasFeature
                    .apply(document.implementation, data), true)
    }, "hasFeature(" + data.map(format_value).join(", ") + ")")
  })
  assert_equals(__wptFeatureCount, 136, 'feature generation count guard');`;
export function guardFeatureScript(script) {
 const first=script.indexOf(original);if(first<0||script.indexOf(original,first+1)>=0)throw Error('hasFeature generator shape changed');
 return script.slice(0,first)+guarded+script.slice(first+original.length);
}
export const FEATURE_SENTINEL=`test(function(){assert_equals(1,2,'feature assertion sentinel')},'__wpt_feature_sentinel__')`;
export function consumeFeatureSentinel(results,before) {
 if(results.length!==before+1)return false;
 const row=results[before];
 if(row.name!=='__wpt_feature_sentinel__'||row.status!==1||row.message!=='assert_equals: feature assertion sentinel expected 2 but got 1')return false;
 results.splice(before,1);return true;
}
