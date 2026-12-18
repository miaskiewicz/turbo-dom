import {validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {NODE_SAME_REALM_SOURCES} from './node-same-realm-program.mjs';
import {SAME_REALM_EVENT_EVIDENCE,validSameRealmEvidence,SAME_REALM_HARNESS,SAME_REALM_REPORTER} from './npm-event-same-realm.mjs';
export const NODE_MAIN_EVIDENCE=Object.freeze({...SAME_REALM_EVENT_EVIDENCE,nodeRealm:'original-node-scripts-private-runtime-v1'});
const order=['promise-before','observer','microtask-after','promise-after','observer-microtask','observer-promise','timer'];
export function validNodeMainResources(file,resources){
 const entry=NODE_SAME_REALM_SOURCES[file],expected={[file]:entry?.sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER,...entry?.helpers};
 return !!entry&&!!resources&&Object.keys(resources).length===Object.keys(expected).length&&Object.entries(expected).every(([key,hash])=>resources[key]===hash);
}
export function validNodeMainEvidence(row){
 const entry=NODE_SAME_REALM_SOURCES[row.file],observer=row.nodeObserver;
 return !!entry&&row.variant==='/'+row.file&&validNodeMainResources(row.file,row.resources)&&validAssertionDelivery(row.assertionHost)&&validSameRealmEvidence(row.windowHost)&&
  row.windowHost.nodeRealm===NODE_MAIN_EVIDENCE.nodeRealm&&row.outputSuppressed===true&&JSON.stringify(row.executedProgram)===JSON.stringify(entry.program)&&
  (!entry.namedGlobals || row.windowHost.namedProvider==='runtime-window'&&JSON.stringify(row.windowHost.namedGlobals)===JSON.stringify(entry.namedGlobals))&&
  (row.file!=='dom/nodes/Element-classlist.html'||observer?.model==='actual-node-main-classlist-observer-v1'&&observer.context==='before-original-source'&&
   JSON.stringify(observer.order)===JSON.stringify(order)&&observer.calls===1&&observer.observer==='canonical-runtime-private-provider'&&observer.record==='one-owned-class-attribute'&&
   observer.receiver==='same-observer'&&observer.recordArrayRealm==='node-main'&&observer.assertion==='captured-failure');
}
