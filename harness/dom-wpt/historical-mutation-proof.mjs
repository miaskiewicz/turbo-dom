// The historical fixture only asserts that listeners did not fire. Prove each
// exact event type can reach the same listener on detached and connected nodes.
export const HISTORICAL_PROOF_MODEL='nine-types-detached-and-bubbling-assertions';
export const HISTORICAL_TYPES=Object.freeze(['DOMSubtreeModified','DOMNodeInserted','DOMNodeRemoved','DOMNodeRemovedFromDocument','DOMNodeInsertedIntoDocument','DOMCharacterDataModified','DOMAttrModified','DOMAttributeNameChanged','DOMElementNameChanged']);
export const HISTORICAL_PROOF_SCRIPT=`
for(const [i,type] of ${JSON.stringify(HISTORICAL_TYPES)}.entries()) test(()=>{
 const target=document.createElement('div'),body=document.body;let targetCalls=0,bodyCalls=0,otherCalls=0,fired=false;
 function listener(e){fired=true;if(e.currentTarget===target)targetCalls++;else if(e.currentTarget===body)bodyCalls++;else otherCalls++}
 target.addEventListener(type,listener);body.addEventListener(type,listener);
 let detached,connected;
 try {
  target.dispatchEvent(new Event(type,{bubbles:true}));detached=[targetCalls,bodyCalls,otherCalls];
  body.appendChild(target);targetCalls=0;bodyCalls=0;otherCalls=0;fired=false;
  target.dispatchEvent(new Event(type,{bubbles:true}));connected=[targetCalls,bodyCalls,otherCalls];
 } finally {target.removeEventListener(type,listener);body.removeEventListener(type,listener);target.remove()}
 assert_array_equals(detached,[1,0,0]);assert_array_equals(connected,[1,1,0]);assert_false(fired,'historical mutation sentinel');
},'__wpt_historical_'+i+'__');`;
export function consumeHistoricalProof(results,before) {
 if(results.length!==before+9)return false;
 for(let i=0;i<9;i++){const row=results[before+i];if(row.name!==`__wpt_historical_${i}__`||row.status!==1||row.message!=='assert_false: historical mutation sentinel expected false got true')return false;}
 results.splice(before,9);return true;
}
