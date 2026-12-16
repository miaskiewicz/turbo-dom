// Synthetic consumer inputs only. Never execution evidence.
import {OWNED_GLOBAL_MODEL,OWNED_GLOBAL_SOURCES} from '../npm-owned-global-host.mjs';
import {SAME_REALM_HARNESS,SAME_REALM_REPORTER} from '../npm-event-same-realm.mjs';
import {CLASSIC_ASSERTION_ROWS} from '../npm-classic-assertion-proof.mjs';
export function ownedGlobalReceipt(file) {
  const mode='chrome-158',entry=OWNED_GLOBAL_SOURCES[file];
  return {domConformance:mode,resources:{[file]:entry.sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER},executedSourceSha256:entry.scriptSha256,outputSuppressed:true,
    execution:{traceTruncated:false,trace:[{stage:'dom-conformance',engine:'npm',mode,control:'pi-replacement-character',accepted:false}]},
    windowHost:{model:OWNED_GLOBAL_MODEL,scope:'provisional',windowIsActualGlobal:true,privateWindowBrand:true,intrinsics:'node-main-unaltered',methodIdentity:'original-eventtarget-operations',dedicatedIsolate:true,load:'synthetic-untrusted-after-scripts',nodePrototype:'unchanged',runtimePolicy:mode,cleanup:'restored',assertionResults:[...CLASSIC_ASSERTION_ROWS,{name:'__owned_global_foreign__',status:1,message:'assert_throws_js: function "()=>{throw __ownedForeignError}" threw object "TypeError: owned-global-foreign" ("TypeError") expected instance of function "function TypeError() { [native code] }" ("TypeError")'},{name:'__owned_global_listener__',status:1,message:'assert_unreached: owned listener proof Reached unreachable code'}]}};
}
