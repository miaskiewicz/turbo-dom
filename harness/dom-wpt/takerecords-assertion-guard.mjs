import {ASSERTION_HARNESS_SHA256,validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {TAKE_RECORDS,OBSERVER_HELPER,OBSERVER_HELPER_SHA,OBSERVER_AUTHORED_BLOBS} from './cohorts/observer-authored-async.mjs';
export const TAKE_RECORDS_RESOURCES=Object.freeze({
 [TAKE_RECORDS]:OBSERVER_AUTHORED_BLOBS[TAKE_RECORDS],
 [OBSERVER_HELPER]:OBSERVER_HELPER_SHA,
 'resources/testharness.js':ASSERTION_HARNESS_SHA256,
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export function validTakeRecordsAssertionEvidence(row){
 if(row.file!==TAKE_RECORDS)return true;
 const resources=row.resources;
 return row.variant==='/'+TAKE_RECORDS&&!!resources&&Object.keys(resources).length===4&&Object.entries(TAKE_RECORDS_RESOURCES).every(([name,hash])=>resources[name]===hash)&&validAssertionDelivery(row.assertionHost);
}
