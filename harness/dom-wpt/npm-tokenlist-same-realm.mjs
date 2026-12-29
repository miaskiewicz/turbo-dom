import {SAME_REALM_EVENT_EVIDENCE} from './npm-event-same-realm.mjs';
import {TOKENLIST_ITERATION_SOURCE,TOKENLIST_PROOF_EVIDENCE,validTokenListEvidence,validTokenListResources} from './tokenlist-iteration-proof.mjs';

export const TOKENLIST_NODE_SCRIPT_SHA256='fbd5d719a91db1abdd25fc7cd055c723fad588ae1011731486637d30629c5a2f';
export const SAME_REALM_TOKENLIST_SOURCES=Object.freeze({
  [TOKENLIST_ITERATION_SOURCE]:Object.freeze({sha256:'4364ea98b20bfd3e3689c7f958aa2cc11f01d6af90046ab9e9b76a6dbbd45f8f',count:6,namesSha256:'bba91d8c145bee45255637527434270caf59b74016d057803dd9e4999a9172a5'}),
});
export const TOKENLIST_NODE_EVIDENCE=Object.freeze({...SAME_REALM_EVENT_EVIDENCE,model:'npm-tokenlist-owned-node-global-v1',windowIsGlobal:true,tokenListProof:TOKENLIST_PROOF_EVIDENCE,arrayIntrinsics:'engine-node-main-function-and-error-anchored-v2'});
function validOwnedTokenListEvidence(host) {
  return host?.model===TOKENLIST_NODE_EVIDENCE.model && host?.runtimeErrorRealm==='node-main' && host?.windowIsGlobal===true && host?.foreignErrorAssertion==='captured-failure' && host?.assertionSentinel==='captured-failure' && host?.listenerSentinel==='captured-failure' && host?.scope==='provisional';
}
export function validTokenListNodeEvidence(row) {
  return row.file===TOKENLIST_ITERATION_SOURCE && validTokenListResources(row.resources) && validOwnedTokenListEvidence(row.windowHost) &&
    validTokenListEvidence(row.windowHost?.tokenListProof) && row.windowHost?.arrayIntrinsics===TOKENLIST_NODE_EVIDENCE.arrayIntrinsics &&
    row.outputSuppressed===true && row.executedSourceSha256===TOKENLIST_NODE_SCRIPT_SHA256;
}
