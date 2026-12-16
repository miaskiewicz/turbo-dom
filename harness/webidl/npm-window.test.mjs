import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
const root=fileURLToPath(new URL('../..',import.meta.url));
for(const mode of ['spec','chrome-158'])test(`owned Window has data interface globals and restores ${mode}`,()=>{
 const source=`
 import assert from 'node:assert/strict';
 import {createEnvironment} from './src/runtime/index.mjs';
 import {withOwnedGlobalWindow} from './src/runtime/owned-global-window.mjs';
 import {isWindowEventTarget} from './src/runtime/events.mjs';
 const before=Object.getOwnPropertyDescriptors(globalThis),prototype=Object.getPrototypeOf(globalThis);
 const lease=withOwnedGlobalWindow(()=>createEnvironment(undefined,{domConformance:${JSON.stringify(mode)}}));
 assert.equal(lease.environment.window,globalThis);assert.ok(isWindowEventTarget(globalThis));
 for(const name of ['Window','Event','CustomEvent','Node','Document','DocumentFragment','MutationObserver','Range','XPathEvaluator']){
  const d=Object.getOwnPropertyDescriptor(globalThis,name);
  assert.ok(d&&Object.hasOwn(d,'value'),name);assert.equal(d.writable,true,name);assert.equal(d.configurable,true,name);assert.equal(d.enumerable,false,name);
 }
 const documentGetter=Object.getOwnPropertyDescriptor(globalThis,'document').get;
 assert.equal(typeof documentGetter,'function');assert.equal(documentGetter.call(globalThis),lease.environment.document);
 const event=globalThis.Event;globalThis.Event=42;assert.equal(globalThis.Event,42);globalThis.Event=event;
 lease.close();assert.equal(isWindowEventTarget(globalThis),false);
 assert.equal(Object.getPrototypeOf(globalThis),prototype);const after=Object.getOwnPropertyDescriptors(globalThis);assert.deepEqual(Reflect.ownKeys(after),Reflect.ownKeys(before));for(const key of Reflect.ownKeys(before))for(const field of Reflect.ownKeys(before[key]))assert.ok(Object.is(after[key][field],before[key][field]),String(key)+'.'+field);
 `;
 const result=spawnSync(process.execPath,['--input-type=module','-e',source],{cwd:root,encoding:'utf8',timeout:15000});
 assert.equal(result.status,0,result.stderr);
});
