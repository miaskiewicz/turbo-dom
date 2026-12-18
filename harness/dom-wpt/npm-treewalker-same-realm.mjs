import {SAME_REALM_EVENT_EVIDENCE,SAME_REALM_HARNESS,SAME_REALM_REPORTER,validSameRealmEvidence} from './npm-event-same-realm.mjs';
import {NPM_TREEWALKER,NPM_TREEWALKER_SHA256} from './cohorts/npm-treewalker.mjs';

const helper=Object.freeze({'dom/traversal/support/assert-node.js':'f0acc4e2b3b9b154a586126d25889c727c2b2f4118478d9359016255ce771096'});
export const SAME_REALM_TREEWALKER_SOURCES=Object.freeze({
  [NPM_TREEWALKER]:Object.freeze({sha256:NPM_TREEWALKER_SHA256,count:5,namesSha256:'d6fd5993b59605135e99fb8d1f74258dee7b1426fe66ba797e79f0e0c37e9120',scriptSha256:'19ad14101e96c23bb54ef7eae88f7de4da4ef05cd0e91038e99898b497fa1302',helpers:Object.freeze({})}),
  'dom/traversal/TreeWalker-basic.html':Object.freeze({sha256:'5af8226112ff607bada1179fc8257aa6365c62229a05cd535003308c5f6c7f8d',count:6,namesSha256:'455f321f4430088b47d22470ee569950f0c86855c843eba463924a090c89f35b',scriptSha256:'ef30fa6d01a6bea3f8ccdd0ed8a37a5bfd826a680ea4273a0946f45b096245b9',helpers:helper}),
  'dom/traversal/TreeWalker-currentNode.html':Object.freeze({sha256:'6c248d24e55e35ced42d1d85a56e67a1fe4e2201ec23facd2ce0eca053fcf7e7',count:4,namesSha256:'acb6c47a7534956a0ec6d8a4c76b77d2667cede5c31658f3623e694fc5d73caa',scriptSha256:'250555db20537f0c492a1d4e4000388d8dc81085a4a334ea24b95764a78b84d0',helpers:helper}),
});
export const TREEWALKER_NODE_EVIDENCE=Object.freeze({...SAME_REALM_EVENT_EVIDENCE,typeErrorIntrinsic:'canonical-runtime-event-engine-checked-v1',source:'exact-inline-and-helpers'});
export function treeWalkerNodeEvidence(file) {return {...TREEWALKER_NODE_EVIDENCE,helperAssertion:Object.keys(SAME_REALM_TREEWALKER_SOURCES[file].helpers).length?'captured-wpt-failure':'not-required'};}
export const TREEWALKER_HELPER_SENTINEL=`assert_node(document.createTextNode('treewalker helper proof'),{type:Text,nodeType:3,nodeValue:'treewalker helper proof'});test(()=>assert_node(document.createTextNode('treewalker helper proof'),{type:Comment,nodeType:8}),'__same_realm_treewalker_helper')`;
export function consumeTreeWalkerHelperProof(results,before) {
  if(results.length!==before+1)return false;
  const row=results[before];
  if(row.name!=='__same_realm_treewalker_helper' || row.status!==1 || row.message!=='assert_true: Node type mismatch: actual = 3, expected = 8 expected true got false')return false;
  results.splice(before,1);return true;
}
export function validTreeWalkerNodeResources(file,resources) {
  const entry=SAME_REALM_TREEWALKER_SOURCES[file];
  const expected={[file]:entry?.sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER,...entry?.helpers};
  return !!entry && !!resources && Object.keys(resources).length===Object.keys(expected).length && Object.entries(expected).every(([name,sha])=>resources[name]===sha);
}
export function validTreeWalkerNodeEvidence(row) {
  const entry=SAME_REALM_TREEWALKER_SOURCES[row.file],host=row.windowHost;
  return !!entry && validTreeWalkerNodeResources(row.file,row.resources) && validSameRealmEvidence(host) &&
    host.typeErrorIntrinsic===TREEWALKER_NODE_EVIDENCE.typeErrorIntrinsic && host.source==='exact-inline-and-helpers' && host.helperAssertion===treeWalkerNodeEvidence(row.file).helperAssertion &&
    row.outputSuppressed===true && row.executedSourceSha256===entry.scriptSha256 && !!row.executedHelpers &&
    Object.keys(row.executedHelpers).length===Object.keys(entry.helpers).length && Object.entries(entry.helpers).every(([name,sha])=>row.executedHelpers[name]===sha);
}
