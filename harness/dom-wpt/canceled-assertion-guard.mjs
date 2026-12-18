import {ASSERTION_HARNESS_SHA256,validAssertionDelivery} from './assertion-delivery-proof.mjs';
export const CANCELED_SOURCE='dom/events/Event-dispatch-bubble-canceled.html';
export const CANCELED_RESOURCES=Object.freeze({
 [CANCELED_SOURCE]:'afa7b61cd7cc2ebd6dea7ae6c0412006bab1665ae1b1c21298e543a1430af193',
 'resources/testharness.js':ASSERTION_HARNESS_SHA256,
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export function validCanceledAssertionEvidence(row){
 if(row.file!==CANCELED_SOURCE)return true;
 const resources=row.resources;
 return row.variant==='/'+CANCELED_SOURCE&&!!resources&&Object.keys(resources).length===3&&Object.entries(CANCELED_RESOURCES).every(([name,hash])=>resources[name]===hash)&&validAssertionDelivery(row.assertionHost);
}
