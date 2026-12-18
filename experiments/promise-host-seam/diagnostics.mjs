import {promiseHooks} from 'node:v8';
import {AsyncLocalStorage} from 'node:async_hooks';
import {loadPromiseHost} from './host.mjs';
const host=loadPromiseHost();
if(!host.available)throw Error(`No faithful seam: ${host.reason}`);
const source=Promise.resolve(1),noop=()=>{},records={};
for(const kind of ['native','js']){
 const events=[];
 const stop=promiseHooks.onInit((promise,parent)=>events.push({promise,parent}));
 const result=kind==='native'?host.react(source,noop,noop):source.then(noop,noop);
 stop();
 records[kind]={createdPromises:events.length,resultObserved:events.some(e=>e.promise===result),resultParentIsSource:events.some(e=>e.promise===result&&e.parent===source)};
 await result;
}
const unhandled=[],error=Error('unchecked handler');
process.on('unhandledRejection',(reason,promise)=>unhandled.push({sameReason:reason===error}));
host.react(Promise.resolve(),()=>{throw error;},noop);
await new Promise(resolve=>setImmediate(resolve));
records.ignoredThrowingHandler=unhandled;
console.log(JSON.stringify({node:process.version,v8:process.versions.v8,records,note:'Public API creates a derived intrinsic Promise. Observable internal callbacks must consume their errors and return undefined.'},null,2));
