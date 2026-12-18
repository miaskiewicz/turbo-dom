import {ASSERTION_HARNESS_SHA256,validAssertionDelivery} from './assertion-delivery-proof.mjs';
export const PASSIVE_SOURCE='dom/events/AddEventListenerOptions-passive.any.js';
export const PASSIVE_VARIANT='/'+PASSIVE_SOURCE.replace(/\.js$/,'.html');
export const PASSIVE_RESOURCES=Object.freeze({
 [PASSIVE_SOURCE]:'521c3c08a44b4aaab640dc5fdd0140afed0b9d3f5c290327aeed8824f4482e3c',
 'resources/testharness.js':ASSERTION_HARNESS_SHA256,
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export function validPassiveResources(resources){return !!resources&&Object.keys(resources).length===3&&Object.entries(PASSIVE_RESOURCES).every(([name,hash])=>resources[name]===hash);}
export function validPassiveAssertionEvidence(row){
 if(row.file!==PASSIVE_SOURCE)return true;
 return row.variant===PASSIVE_VARIANT&&validPassiveResources(row.resources)&&validAssertionDelivery(row.assertionHost);
}
