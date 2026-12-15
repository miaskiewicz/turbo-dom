// The pinned fixture's for-of loop can pass without an iteration.
export const COLLECTION_ITERABLE_SOURCE='dom/collections/HTMLCollection-iterator.html';
export const COLLECTION_PROOF_MODEL='guarded-collection-count-and-captured-assertion-v1';
export const COLLECTION_PROOF_EVIDENCE=Object.freeze({model:COLLECTION_PROOF_MODEL,source:'exact-transformed',guard:'loop-count',assertion:'captured-wpt-failure',output:'suppressed'});
export const validCollectionEvidence=host=>!!host&&Object.entries(COLLECTION_PROOF_EVIDENCE).every(([key,value])=>host[key]===value);
const pinned=Object.freeze({
 [COLLECTION_ITERABLE_SOURCE]:'bb8f7c95f0eda0085ab3aa7e73c2e62a5de2c0cff877bdd5fdcb323c9d89d9cf',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export const validCollectionResources=resources=>!!resources&&Object.keys(resources).length===3&&Object.entries(pinned).every(([name,hash])=>resources[name]===hash);
const original=`  for (const element of paragraphs) {
    assert_equals(element.getAttribute("id"), ids[idx++]);
  }`;
const guarded=original+`\n  assert_equals(idx, 5, 'collection iteration count guard');`;
export function guardCollectionScript(script) {
 const first=script.indexOf(original);if(first<0||script.indexOf(original,first+1)>=0)throw Error('HTMLCollection loop shape changed');
 return script.slice(0,first)+guarded+script.slice(first+original.length);
}
export const COLLECTION_SENTINEL=`test(function(){for(const node of document.getElementsByTagName('p')){assert_equals(node.getAttribute('id'),'__collection_guard__','collection assertion sentinel')}assert_unreached('collection iteration missing')},'__wpt_collection_sentinel__')`;
export function consumeCollectionSentinel(results,before) {
 if(results.length!==before+1)return false;
 const row=results[before];
 if(row.name!=='__wpt_collection_sentinel__'||row.status!==1||row.message!=='assert_equals: collection assertion sentinel expected "__collection_guard__" but got "1"')return false;
 results.splice(before,1);return true;
}
