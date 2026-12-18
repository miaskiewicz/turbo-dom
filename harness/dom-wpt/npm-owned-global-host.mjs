import {canonicalConformanceMode} from './conformance-mode.mjs';
import {validClassicAssertionRows} from './npm-classic-assertion-proof.mjs';
import {SAME_REALM_HARNESS,SAME_REALM_REPORTER} from './npm-event-same-realm.mjs';
export const OWNED_GLOBAL_MODEL='npm-owned-node-global-v1';
export const OWNED_GLOBAL_SOURCES=Object.freeze({__proto__:null,
  'dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html':Object.freeze({__proto__:null,terminalDeclaration:Object.freeze({__proto__:null,name:'collectReportedErrors',sourceSha256:'e56f5b26a1098d1c7f098c008b86740d1cac47abf8e5d94cb3ef655eccc436c2'}),sha256:'3a6a644cff8bc37f6d7d7cb4d5eaaa96775707dbd0f46533010727904139528d',scriptSha256:'165d27102fddd794d9082d0a6d0f342d648bfc12be9ca40b72ce9745775de5a2',names:Object.freeze(['reports a TypeError when the handleEvent getter caught an exception before returning a non-callable value','reports a TypeError when a previous listener caught an exception'])}),
  'dom/window-extends-event-target.html':Object.freeze({__proto__:null,sha256:'01ca793370c6ab64a875d3e3408b16fa96c2a264a2eb6bf2b37b8fe3104bd849',scriptSha256:'a6b72624476a11d14fc8c7863e349e023de44d5d60c0014b5e7b9b4383019e69',names:Object.freeze(['EventTarget methods on Window instances are inherited from the EventTarget prototype','window.addEventListener respects custom `this`','window.addEventListener treats nullish `this` as `window`'])}),
  'dom/events/event-global-set-before-handleEvent-lookup.window.js':Object.freeze({__proto__:null,sha256:'b82b93e4a5f9282e8da0e5fc2bdfccf87f54d388b70789fb38623adf07a2b6dc',scriptSha256:'b82b93e4a5f9282e8da0e5fc2bdfccf87f54d388b70789fb38623adf07a2b6dc',names:Object.freeze(["window.event is set before 'handleEvent' lookup"])}),
});
export function validOwnedGlobalResources(file,resources) {
  const entry=OWNED_GLOBAL_SOURCES[file],expected={[file]:entry?.sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER};
  return !!entry&&!!resources&&Object.keys(resources).length===3&&Object.entries(expected).every(([name,sha])=>resources[name]===sha);
}
export function validOwnedGlobalAssertions(rows) {
  const foreign=rows?.[9],listener=rows?.[10];
  return Array.isArray(rows)&&rows.length===11&&validClassicAssertionRows(rows.slice(0,9))&&
    foreign?.name==='__owned_global_foreign__'&&foreign.status===1&&foreign.message==='assert_throws_js: function "()=>{throw __ownedForeignError}" threw object "TypeError: owned-global-foreign" ("TypeError") expected instance of function "function TypeError() { [native code] }" ("TypeError")'&&
    listener?.name==='__owned_global_listener__'&&listener.status===1&&listener.message==='assert_unreached: owned listener proof Reached unreachable code';
}
export function validOwnedGlobalEvidence(row) {
  const host=row.windowHost,entry=OWNED_GLOBAL_SOURCES[row.file];
  return !!entry&&canonicalConformanceMode(row.domConformance)&&row.authoredHost===undefined&&row.generatedHost===undefined&&validOwnedGlobalResources(row.file,row.resources)&&host?.model===OWNED_GLOBAL_MODEL&&host.scope==='provisional'&&host.windowIsActualGlobal===true&&host.privateWindowBrand===true&&host.intrinsics==='node-main-unaltered'&&host.methodIdentity==='original-eventtarget-operations'&&host.dedicatedIsolate===true&&host.load==='synthetic-untrusted-after-scripts'&&(entry.terminalDeclaration?row.execution?.status===0&&row.execution.signal===null&&row.execution.errorCode===null&&host.cleanup==='terminal-process-disposal'&&host.cleanupError==='Owned global Window cleanup failed'&&host.privateEventAndReportAuthorityRevoked===true&&host.remainingGlobal===entry.terminalDeclaration.name&&host.remainingGlobalSourceSha256===entry.terminalDeclaration.sourceSha256:host.cleanup==='restored')&&host.nodePrototype==='unchanged'&&host.runtimePolicy===row.domConformance&&row.outputSuppressed===true&&row.executedSourceSha256===entry.scriptSha256&&validOwnedGlobalAssertions(host.assertionResults);
}
