export const TOKENLIST_ITERATION_SOURCE='dom/lists/DOMTokenList-iteration.html';
export const TOKENLIST_PROOF_EVIDENCE=Object.freeze({model:'guarded-tokenlist-count-and-captured-assertion-v1',source:'exact-transformed',guard:'iteration-and-callback-count',assertion:'captured-wpt-failure',output:'suppressed'});
export const validTokenListEvidence=host=>!!host&&Object.entries(TOKENLIST_PROOF_EVIDENCE).every(([key,value])=>host[key]===value);
const pinned=Object.freeze({
 [TOKENLIST_ITERATION_SOURCE]:'4364ea98b20bfd3e3689c7f958aa2cc11f01d6af90046ab9e9b76a6dbbd45f8f',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export const validTokenListResources=resources=>!!resources&&Object.keys(resources).length===3&&Object.entries(pinned).every(([name,hash])=>resources[name]===hash);
export function guardTokenListScript(script) {
 for(const [needle,added] of [
  ['    var entries = [...list.entries()];',"\n    assert_equals(entries.length, 2, 'tokenlist entries count guard');"],
  ['    assert_equals(cur, entries.length, "length");',"\n    assert_equals(cur, 2, 'tokenlist callback count guard');"],
  ['    entries = [...entries];',"\n    assert_equals(entries.length, 2, 'tokenlist entries count guard');"],
 ]) {const first=script.indexOf(needle);if(first<0||script.indexOf(needle,first+1)>=0)throw Error('DOMTokenList fixture shape changed');script=script.slice(0,first)+needle+added+script.slice(first+needle.length);}
 return script;
}
export const TOKENLIST_SENTINEL=`test(function(){document.querySelector('span').classList.forEach(function(){assert_equals(1,2,'tokenlist assertion sentinel')});assert_unreached('tokenlist callback missing')},'__wpt_tokenlist_sentinel__')`;
export function consumeTokenListSentinel(results,before) {
 if(results.length!==before+1)return false;
 const row=results[before];
 if(row.name!=='__wpt_tokenlist_sentinel__'||row.status!==1||row.message!=='assert_equals: tokenlist assertion sentinel expected 2 but got 1')return false;
 results.splice(before,1);return true;
}
