import {validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {SAME_REALM_EVENT_EVIDENCE,validSameRealmEvidence,SAME_REALM_HARNESS,SAME_REALM_REPORTER} from './npm-event-same-realm.mjs';
// These exact authored fixtures run unchanged in the genuine runtime realm.
export const SAME_REALM_COLLECTION_SOURCES=Object.freeze({
  "dom/nodes/Node-childNodes.html":Object.freeze({sha256:'fc7abdb60f2ac3abaa8e370e797893d4b0e03e9310a4eddb64587938f14f5666',scriptSha256:'f3a982cf93666ee680e264267b983e38537c456e3c4acf6c181f4c5473552ab1',count:6,namesSha256:'054ed65ae817d9c20029fd7b41b67761a3429cdff9afe2cec5730218db713189'}),
  "dom/collections/HTMLCollection-as-prototype.html":Object.freeze({sha256:'a7d839cd7d1f912b9544ba61e16351fbd1d9318bc723d8f247ba65a4196c1a02',scriptSha256:'55b094d66c3379b77082980822a2a8c90a942e347d00811ee79cea74fc7707be',count:2,namesSha256:'020de52ea316b7394389c1840d1decd8824723b24d585a1100b33d5cdc6e6273'}),
});
export const COLLECTION_NODE_EVIDENCE=Object.freeze({...SAME_REALM_EVENT_EVIDENCE,collectionRealm:'private-branded-live-node-main-v1',arrayIntrinsics:'engine-node-main-function-and-error-anchored-v2'});
export function validCollectionNodeResources(file,resources) {
  const source=SAME_REALM_COLLECTION_SOURCES[file];
  const expected={[file]:source?.sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER};
  return !!source && !!resources && Object.keys(resources).length===3 && Object.entries(expected).every(([name,hash])=>resources[name]===hash);
}
export function validCollectionNodeEvidence(row) {
  return validAssertionDelivery(row.assertionHost) && validCollectionNodeResources(row.file,row.resources) && validSameRealmEvidence(row.windowHost) &&
    row.outputSuppressed===true && row.executedSourceSha256===SAME_REALM_COLLECTION_SOURCES[row.file]?.scriptSha256 &&
    row.windowHost?.collectionRealm===COLLECTION_NODE_EVIDENCE.collectionRealm && row.windowHost?.arrayIntrinsics===COLLECTION_NODE_EVIDENCE.arrayIntrinsics;
}
