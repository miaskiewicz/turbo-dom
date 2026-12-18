// A fresh Node process gives the runtime a real owned Window global.
import vm from 'node:vm';
import {readFileSync,writeSync} from 'node:fs';
import {createEnvironment} from '../../src/runtime/index.mjs';
import {withOwnedGlobalWindow} from '../../src/runtime/owned-global-window.mjs';
import {isWindowEventTarget} from '../../src/runtime/events.mjs';
import {isNativeHTMLCollection} from '../../src/runtime/collections.mjs';
const write=writeSync,exit=process.exit.bind(process),schedule=setTimeout,cancel=clearTimeout;
const NativePromise=Promise,stringify=JSON.stringify,run=vm.runInThisContext;
const [path,mode,register]=process.argv.slice(2),scripts=JSON.parse(readFileSync(path,'utf8'));
let lease,data,host={},timers=new Set();
try {
 lease=withOwnedGlobalWindow(()=>createEnvironment('<!doctype html><html><head></head><body></body></html>',{parser:'native',collectionBackend:'native',domConformance:mode==='strict'?'spec':'chrome',chromeVersion:mode==='chrome'?158:undefined}));
 const env=lease.environment;
 host={node:process.version,realm:'runtime-owned-node-global',windowIsGlobal:env.window===globalThis,privateWindowBrand:isWindowEventTarget(globalThis),documentWindow:env.document.defaultView===globalThis,windowPrototype:Object.getPrototypeOf(globalThis)===Window.prototype,nativeHTMLCollection:isNativeHTMLCollection(document.children),parser:'native',domBackend:'js',conformance:env.conformance};
 if(!host.windowIsGlobal||!host.privateWindowBrand||!host.documentWindow||!host.windowPrototype||!host.nativeHTMLCollection)throw Error('Owned Window/native collection controls failed');
 globalThis.setTimeout=(fn,ms,...a)=>{const t=schedule(fn,ms,...a);timers.add(t);return t;};globalThis.clearTimeout=cancel;
 run(scripts[0],{filename:'testharness.js',timeout:30000});run(register);
 for(let n=1;n<scripts.length;n++)run(scripts[n],{filename:`idl-script-${n}.js`,timeout:30000});
 run("done(); dispatchEvent(new Event('load'));");
 await new NativePromise(r=>schedule(r,50));
 data={results:globalThis.__idlResults,complete:globalThis.__idlComplete};
}catch(e){data={results:globalThis.__idlResults??[],complete:null,error:String(e?.stack??e?.message??e)};}
finally {
 for(const timer of timers)cancel(timer);
 // WPT declares nonconfigurable globals. This dedicated process is disposable.
 try{lease?.close();host.cleanup='restored';}catch(e){host.cleanup='terminal-process-disposal';host.cleanupMessage=String(e?.message??e);host.privateWindowBrandRevoked=!isWindowEventTarget(globalThis);if(!host.privateWindowBrandRevoked)data={...data,error:'Window authority remained after cleanup',complete:null};}
}
write(1,stringify({host,...data}));exit(0);
