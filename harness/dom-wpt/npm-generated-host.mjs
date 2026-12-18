import {OWNED_GLOBAL_SOURCES} from './npm-owned-global-host.mjs';
import {SAME_REALM_EVENT_SOURCES} from './npm-event-same-realm.mjs';
import {SAME_REALM_OBSERVABLE_SOURCES} from './npm-observable-same-realm.mjs';
import {OBSERVABLE_ASYNC_CASES} from './cohorts/observable-async-window.mjs';

export const GENERATED_VM_MODEL='npm-generated-vm-window-v4';
export const GENERATED_VM_HARNESS='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
export function expectsGeneratedVm(engine,file) {
  return engine==='npm' && /\.(?:any|window)\.js$/.test(file) &&
    !Object.hasOwn(OWNED_GLOBAL_SOURCES,file) &&
    !Object.hasOwn(SAME_REALM_EVENT_SOURCES,file) &&
    !Object.hasOwn(SAME_REALM_OBSERVABLE_SOURCES,file) &&
    !OBSERVABLE_ASYNC_CASES.includes(file) &&
    file!=='dom/events/AddEventListenerOptions-passive.any.js';
}
export function validGeneratedVm(row) {
  const proof=row.generatedHost;
  return proof?.model===GENERATED_VM_MODEL && proof.globalThisIsGlobal===true && proof.documentIsRuntime===true && proof.defaultViewIsRuntime===true &&
    proof.windowIsRuntime===(row.file==='dom/events/event-global-set-before-handleEvent-lookup.window.js') && proof.windowIsGlobal===(row.file!=='dom/events/event-global-set-before-handleEvent-lookup.window.js') &&
    proof.defaultViewIsGlobal===false && proof.runtimeErrorRealm==='foreign-to-vm' &&
    proof.failedAssertion==='captured-failure' && proof.foreignErrorAssertion==='captured-failure';
}

// Run in the fixture's VM with the real pinned WPT harness. The foreign error
// comes from the runtime, without changing either realm's Error constructors.
export const GENERATED_VM_SENTINEL=`
test(()=>assert_true(false,'generated VM assertion sentinel'),'__generated_vm_failure__');
test(()=>assert_throws_js(TypeError,()=>{throw __generatedVmForeignError}), '__generated_vm_foreign__');
`;
export function consumeGeneratedVmProof(results,before) {
  const rows=results.slice(before);
  if(rows.length!==2 || rows[0].name!=='__generated_vm_failure__' || rows[1].name!=='__generated_vm_foreign__' ||
      rows.some(row=>row.status!==1) || !rows[0].message?.includes('generated VM assertion sentinel') ||
      !rows[1].message?.includes('expected instance of function'))return false;
  results.splice(before,2);return true;
}
