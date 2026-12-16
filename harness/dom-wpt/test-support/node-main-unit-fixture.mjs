// Shape-only consumer fixtures; never execution evidence.
import {NODE_SAME_REALM_SOURCES} from '../node-same-realm-program.mjs';
import {NODE_MAIN_EVIDENCE} from '../npm-node-same-realm.mjs';
import {SAME_REALM_HARNESS,SAME_REALM_REPORTER} from '../npm-event-same-realm.mjs';
import {ASSERTION_DELIVERY_MODEL,ASSERTION_CAPTURE_SHA256,ASSERTION_FAILURES} from '../assertion-delivery-proof.mjs';
export function nodeMainUnitFixture(file='dom/nodes/Element-classlist.html'){
 const entry=NODE_SAME_REALM_SOURCES[file];return {file,variant:'/'+file,outputSuppressed:true,windowHost:NODE_MAIN_EVIDENCE,
 resources:{[file]:entry.sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER,...entry.helpers},executedProgram:entry.program,
 assertionHost:{model:ASSERTION_DELIVERY_MODEL,captureSha256:ASSERTION_CAPTURE_SHA256,engineRoots:true,assertionRoot:true,registrationRoot:true,observations:ASSERTION_FAILURES.map(({name,message})=>({name,message,callable:true,identityMatches:true,threw:true,assertionPrototypeMatches:true}))},
 nodeObserver:{model:'actual-node-main-classlist-observer-v1',context:'before-original-source',order:['promise-before','observer','microtask-after','promise-after','observer-microtask','observer-promise','timer'],calls:1,observer:'canonical-runtime-private-provider',record:'one-owned-class-attribute',receiver:'same-observer',recordArrayRealm:'node-main',assertion:'captured-failure'}};
}
