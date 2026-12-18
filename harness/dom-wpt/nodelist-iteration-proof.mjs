// Exact WPT source needs a post-loop count: its original for-of test can pass
// without entering the loop. Both local hosts mark this adaptation provisional.
export const NODELIST_ITERABLE_SOURCE='dom/nodes/NodeList-Iterable.html';
export const NODELIST_PROOF_MODEL='guarded-loop-count-and-captured-assertion-v1';
export const NODELIST_PROOF_EVIDENCE=Object.freeze({model:NODELIST_PROOF_MODEL,source:'exact-transformed',guard:'loop-count',assertion:'captured-wpt-failure',output:'suppressed'});
export const validNodeListEvidence=host=>!!host&&Object.entries(NODELIST_PROOF_EVIDENCE).every(([key,value])=>host[key]===value);
const pinned=Object.freeze({
 [NODELIST_ITERABLE_SOURCE]:'b624deb9da996e9e26de16050064b9254e87f46da9d7f634a451c5b466c225c3',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export const validNodeListResources=resources=>!!resources&&Object.keys(resources).length===3&&Object.entries(pinned).every(([name,hash])=>resources[name]===hash);
const original=`        for(var node of paragraphs){
            assert_equals(node.getAttribute('id'), ids[idx++]);
        }`;
const guarded=original+`\n        assert_equals(idx, 5, 'nodelist iteration count guard');`;
export function guardNodeListScript(script) {
 const first=script.indexOf(original);if(first<0||script.indexOf(original,first+1)>=0)throw Error('NodeList loop shape changed');
 return script.slice(0,first)+guarded+script.slice(first+original.length);
}
export const NODELIST_SENTINEL=`test(function(){for(const node of document.querySelectorAll('p')){assert_equals(node.getAttribute('id'),'__nodelist_guard__','nodelist assertion sentinel')}assert_unreached('nodelist iteration missing')},'__wpt_nodelist_sentinel__')`;
export function consumeNodeListSentinel(results,before) {
 if(results.length!==before+1)return false;
 const row=results[before];
 if(row.name!=='__wpt_nodelist_sentinel__'||row.status!==1||row.message!=='assert_equals: nodelist assertion sentinel expected "__nodelist_guard__" but got "1"')return false;
 results.splice(before,1);return true;
}
