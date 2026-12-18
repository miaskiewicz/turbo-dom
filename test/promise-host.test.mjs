import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {spawnSync} from 'node:child_process';
import {readFileSync,mkdtempSync,cpSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {getObservableSupport,createEnvironment} from '../src/runtime/index.mjs';
import {promiseHost,loadPromiseHost} from '../src/runtime/promise-host.mjs';
import {targetFor,processTarget} from '../src/runtime/promise-host-target.mjs';
const host=promiseHost(), native={skip:host.available?false:`Observable host unavailable: ${host.reason}`};

test('Observable capability keeps native defaults and explicit opt-outs separate',()=>{
  const support=getObservableSupport();assert.equal(support.available,host.available);
  assert.equal(Object.isFrozen(support),true);assert.equal(Object.hasOwn(support,'react'),false);assert.equal(Object.hasOwn(support,'isPromise'),false);
  if(process.env.TURBO_DOM_PROMISE_HOST_REQUIRED==='1')assert.equal(support.available,true,JSON.stringify(support));
  const env=createEnvironment();
  assert.equal(typeof env.window.Observable,host.available?'function':'undefined');
  const optedOut=createEnvironment(undefined,{observable:false});assert.equal(optedOut.window.Observable,undefined);assert.equal('when' in optedOut.window.EventTarget.prototype,false);
  if(host.available){assert.equal(typeof createEnvironment(undefined,{observable:true}).window.Observable,'function');assert.equal(support.backend,'public-v8-promise-then');}
  else{assert.equal(typeof support.reason,'string');assert.equal('Observable' in env.window,false);assert.equal('Subscriber' in env.window,false);assert.equal('when' in env.window,false);assert.equal('when' in new env.window.EventTarget(),false);assert.equal(env.globalKeys.includes('Observable'),false);}
  assert.equal(env.document.body.localName,'body');
});

test('native host ignores sealed then, constructor and species getters',native,async()=>{
  const {window:w}=createEnvironment(undefined,{observable:true}),reads=[],value={identity:true};
  for(const mode of ['constructor','species']){
    const promise=Promise.resolve(value);
    Object.defineProperty(promise,'then',{get(){reads.push('then');throw Error('then')}});
    Object.defineProperty(promise,'constructor',mode==='constructor'?{get(){reads.push('constructor');throw Error('constructor')}}:{value:{get [Symbol.species](){reads.push('species');throw Error('species')}}});
    Object.freeze(promise);
    assert.deepEqual(await w.Observable.from(promise).toArray(),[value]);
  }
  assert.deepEqual(reads,[]);
});

test('native host handles foreign promises with callback identity and async registration order',native,async()=>{
  const context=vm.createContext({}),promise=vm.runInContext(`Object.defineProperty(Promise.resolve({foreign:true}),'constructor',{get(){throw Error('constructor')}})`,context);
  const value=await new Promise((resolve,reject)=>host.react(promise,resolve,reject));
  assert.equal(Object.getPrototypeOf(value),vm.runInContext('Object.prototype',context));
  let resolve;const pending=new Promise(done=>{resolve=done;}),events=[];
  const result=host.react(pending,item=>events.push(item),()=>assert.fail('rejected'));
  resolve('native');queueMicrotask(()=>events.push('queued'));assert.deepEqual(events,[]);await result;assert.deepEqual(events,['native','queued']);
  assert.throws(()=>host.react(new Proxy(Promise.resolve(),{}),()=>{},()=>{}),TypeError);
});

test('private Observable reactions discard callback returns and contain reporting failures',native,()=>{
  const url=new URL('../src/runtime/index.mjs',import.meta.url).href;
  const result=spawnSync(process.execPath,['--input-type=module','-e',`
    const logs=[];console.error=error=>logs.push(error.message);
    const {createEnvironment}=await import(${JSON.stringify(url)});const w=createEnvironment(undefined,{observable:true}).window;
    const unhandled=[];process.on('unhandledRejection',error=>unhandled.push(error.message));
    let reads=0;const result={get then(){reads++;throw Error('return assimilated');}};
    w.Observable.from(Promise.resolve(1)).subscribe(()=>result);await new Promise(resolve=>setImmediate(resolve));
    Object.defineProperty(w.ErrorEvent.prototype,'type',{set(){throw Error('reporter failure')}});
    w.Observable.from(Promise.reject(Error('source'))).subscribe();
    await new Promise(resolve=>setImmediate(resolve));process.stdout.write(JSON.stringify({logs,unhandled,reads}));
  `],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),{logs:['source'],unhandled:[],reads:0});
});

test('target resolution keeps ABI and libc payload selection explicit',()=>{
  for(const [input,expected] of [
    [{platform:'darwin',arch:'arm64'},'darwin-arm64'],[{platform:'darwin',arch:'x64'},'darwin-x64'],
    [{platform:'win32',arch:'x64'},'win32-x64-msvc'],[{platform:'win32',arch:'arm64'},null],
    [{platform:'linux',arch:'x64',glibc:true},'linux-x64-gnu'],[{platform:'linux',arch:'x64',glibc:false},'linux-x64-musl'],
    [{platform:'linux',arch:'arm64',glibc:true},'linux-arm64-gnu'],[{platform:'linux',arch:'arm64',glibc:false},null],
    [{platform:'linux',arch:'x64'},null],[{platform:'freebsd',arch:'x64'},null],
  ])assert.equal(targetFor(input),expected);
  assert.equal(processTarget({platform:'linux',arch:'x64',report:{getReport:()=>({header:{glibcVersionRuntime:'2.35'}})}}),'linux-x64-gnu');
  assert.equal(processTarget({platform:'linux',arch:'x64',report:{getReport:()=>({header:{}})}}),'linux-x64-musl');
  assert.equal(processTarget({platform:'linux',arch:'x64'}),null);
});

test('loader declines missing capabilities and invalid native metadata',()=>{
  const platform={process:{platform:'darwin',arch:'arm64',versions:{modules:'147'},config:{variables:{v8_enable_pointer_compression:0,v8_enable_sandbox:0}}},fileURLToPath,URLValue:URL,createRequire:()=>()=>{const error=Error('missing');error.code='MODULE_NOT_FOUND';throw error;},isPromise:()=>true};
  assert.equal(loadPromiseHost(null).reason,'non-node-host');
  for(const mutation of [{process:null},{createRequire:null},{fileURLToPath:null},{URLValue:null}])assert.equal(loadPromiseHost({...platform,...mutation}).reason,'non-node-host');
  assert.equal(loadPromiseHost({...platform,process:{platform:'linux',arch:'x64',report:{getReport(){throw Error('report')}}}}).reason,'native-target-unavailable');
  assert.equal(loadPromiseHost({...platform,process:{platform:'unknown',arch:'arm64'}}).reason,'unsupported-native-target');
  for(const modules of [undefined,'unknown',Symbol('abi')])assert.equal(loadPromiseHost({...platform,process:{platform:'darwin',arch:'arm64',versions:{modules}}}).reason,'unknown-node-abi');
  assert.equal(loadPromiseHost(platform).reason,'native-payload-unavailable');
  for(const error of [null,Error('missing'),{get code(){throw Error('code')}}])assert.equal(loadPromiseHost({...platform,createRequire:()=>()=>{throw error;}}).reason,'native-payload-unavailable');
  const valid={apiVersion:1,nodeModuleVersion:147,speciesFree:true,attach(){}};
  const exports=values=>Object.defineProperties({},Object.fromEntries(Object.entries(values).map(([name,value])=>[name,{value}])));
  for(const binding of [null,new Proxy({},{getOwnPropertyDescriptor(){throw Error('metadata')}})])assert.equal(loadPromiseHost({...platform,createRequire:()=>()=>binding}).reason,'native-api-invalid');
  for(const mutation of [{apiVersion:2},{nodeModuleVersion:127},{speciesFree:false},{attach:null}])assert.equal(loadPromiseHost({...platform,createRequire:()=>()=>exports({...valid,...mutation})}).reason,'species-free-api-unavailable');
  assert.equal(loadPromiseHost({...platform,createRequire:()=>()=>exports(valid),isPromise:null}).reason,'species-free-api-unavailable');
  let reads=0;
  for(const binding of [Object.create(valid),Object.defineProperty({},'apiVersion',{get(){reads++;throw Error('getter')}}),valid,Object.defineProperty(exports({...valid,apiVersion:undefined}),'other',{value:true})])assert.equal(loadPromiseHost({...platform,createRequire:()=>()=>binding}).available,false);
  assert.equal(reads,0);
});

test('actual missing optional payload permits module import without a JS fallback',()=>{
  const root=mkdtempSync(join(tmpdir(),'promise-host-absent-'));
  try{
    cpSync(new URL('../src/runtime/',import.meta.url),root,{recursive:true});
    const url=pathToFileURL(join(root,'promise-host.mjs')).href;
    const result=spawnSync(process.execPath,['--input-type=module','-e',`const{promiseHost}=await import(${JSON.stringify(url)});console.log(JSON.stringify(promiseHost()));`],{encoding:'utf8'});
    assert.equal(result.status,0,result.stderr);const state=JSON.parse(result.stdout);assert.equal(state.available,false);assert.equal(state.reason,'native-payload-unavailable');assert.equal(state.code,'MODULE_NOT_FOUND');
  }finally{rmSync(root,{recursive:true,force:true});}
});

test('non-Node hosts import without requiring native modules or exposing a reaction',()=>{
  const source=fileURLToPath(new URL('../src/runtime/promise-host.mjs',import.meta.url));
  const script=`import vm from 'node:vm';import fs from 'node:fs';import {pathToFileURL,fileURLToPath} from 'node:url';const context=vm.createContext({}),modules=new Map(),dynamic=[];function load(url){if(modules.has(url))return modules.get(url);const module=new vm.SourceTextModule(fs.readFileSync(fileURLToPath(url),'utf8'),{context,identifier:url,initializeImportMeta(meta){meta.url=url;},importModuleDynamically(name){dynamic.push(name);throw Error('No Node')}});modules.set(url,module);return module;}const entry=load(pathToFileURL(${JSON.stringify(source)}).href);await entry.link((name,from)=>{if(!name.startsWith('.'))throw Error('unexpected static import '+name);return load(new URL(name,from.identifier).href);});await entry.evaluate();console.log(JSON.stringify({support:entry.namespace.promiseHost(),dynamic}));`;
  const result=spawnSync(process.execPath,['--experimental-vm-modules','--input-type=module','-e',script],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),{support:{available:false,reason:'non-node-host'},dynamic:['node:module']});
});

test('disabling native addons leaves the WASM DOM usable with explicit unavailable support',()=>{
  const runtime=new URL('../src/runtime/index.mjs',import.meta.url).href;
  const result=spawnSync(process.execPath,['--no-addons','--input-type=module','-e',`
    const {createEnvironment,getObservableSupport}=await import(${JSON.stringify(runtime)});
    const env=createEnvironment('<b>wasm</b>',{parser:'wasm'});
    let error;try{createEnvironment(undefined,{parser:'wasm',observable:true});}catch(value){error=value.name;}
    console.log(JSON.stringify({support:getObservableSupport(),text:env.document.body.textContent,observable:typeof env.window.Observable,error}));
  `],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);const value=JSON.parse(result.stdout);
  assert.equal(value.support.available,false);
  if(host.target){
    assert.equal(value.support.reason,'native-payload-unavailable');
    assert.equal(value.support.code,host.code==='MODULE_NOT_FOUND'?'MODULE_NOT_FOUND':'ERR_DLOPEN_DISABLED');
  }else assert.equal(value.support.reason,host.reason);
  assert.equal(value.text,'wasm');assert.equal(value.observable,'undefined');assert.equal(value.error,'NotSupportedError');
});


test('default WASM environments do not discover or load the optional addon',()=>{
  const runtime=new URL('../src/runtime/index.mjs',import.meta.url).href;
  const result=spawnSync(process.execPath,['--input-type=module','-e',`
    import Module from 'node:module';
    const loads=[],original=Module._extensions['.node'];
    Module._extensions['.node']=(module,path)=>{loads.push(path);return original(module,path);};
    const {createEnvironment}=await import(${JSON.stringify(runtime)});
    for(const domConformance of ['chrome-158','spec']){
      const env=createEnvironment('<b>default</b>',{parser:'wasm',domConformance});
      if(env.window.Observable!==undefined||env.window.when!==undefined)throw Error('default exposed Observable');
      if(env.document.body.textContent!=='default')throw Error('DOM broken');
    }
    console.log(JSON.stringify(loads));
  `],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),[]);
});

test('Observable scopes preserve opt-out constructors and shared prototype descriptors',native,()=>{
  const defaults=['chrome-158','spec'].map(domConformance=>createEnvironment(undefined,{domConformance,observable:false}));
  const snapshot=defaults.map(({window:w})=>({target:w.EventTarget,signal:w.AbortSignal,targetDescriptors:Object.getOwnPropertyDescriptors(w.EventTarget.prototype),signalDescriptors:Object.getOwnPropertyDescriptors(w.AbortSignal.prototype)}));
  const chrome=createEnvironment(undefined,{observable:true}).window;
  const spec=createEnvironment(undefined,{observable:true,domConformance:'spec'}).window;
  assert.equal(typeof chrome.Observable,'function');assert.equal(typeof chrome.when,'function');
  assert.equal(typeof chrome.EventTarget.prototype.when,'function');assert.equal(typeof chrome.AbortSignal.prototype.when,'function');
  assert.equal(chrome.document.body.when,chrome.EventTarget.prototype.when);assert.equal(spec.document.body.when,spec.EventTarget.prototype.when);
  assert.equal(typeof spec.EventTarget.prototype.when,'function');assert.equal(typeof spec.AbortSignal.prototype.when,'function');
  assert.equal(new spec.EventTarget().constructor,spec.EventTarget);
  class Child extends spec.EventTarget {}const child=new Child();assert.equal(child instanceof Child,true);assert.equal(child instanceof spec.EventTarget,true);
  for(const [index,{window:w}] of defaults.entries()){
    assert.equal(w.Observable,undefined);assert.equal(w.when,undefined);
    assert.equal(w.EventTarget,snapshot[index].target);assert.equal(w.AbortSignal,snapshot[index].signal);
    for(const [prototype,before] of [[w.EventTarget.prototype,snapshot[index].targetDescriptors],[w.AbortSignal.prototype,snapshot[index].signalDescriptors]]){
      const after=Object.getOwnPropertyDescriptors(prototype);
      assert.deepEqual(Reflect.ownKeys(after),Reflect.ownKeys(before));
      for(const key of Reflect.ownKeys(before))assert.deepEqual(after[key],before[key]);
    }
  }
  for(const observable of [null,1,'true',{},()=>{}])assert.throws(()=>createEnvironment(undefined,{observable}),{name:'TypeError',message:'turbo-dom: observable must be a boolean'});
  assert.equal(createEnvironment(undefined,{observable:false}).window.Observable,undefined);
});

test('ABI147 declines unqualified V8 configurations before loading any addon',()=>{
 let loads=0;const variables={v8_enable_pointer_compression:0,v8_enable_sandbox:0};
 const platform={process:{platform:'darwin',arch:'arm64',versions:{modules:'147'},config:{variables}},fileURLToPath,URLValue:URL,createRequire:()=>()=>{loads++;throw Error('must not load');},isPromise:()=>true};
 for(const value of [undefined,null,{}, {v8_enable_pointer_compression:1,v8_enable_sandbox:0},{v8_enable_pointer_compression:0,v8_enable_sandbox:1},{v8_enable_pointer_compression:false,v8_enable_sandbox:0}]){
  const result=loadPromiseHost({...platform,process:{...platform.process,config:{variables:value}}});
  assert.equal(result.available,false);assert.equal(result.reason,'unsupported-native-build');
 }
 const processObject={...platform.process};Object.defineProperty(processObject,'config',{get(){throw Error('unavailable config');}});
 assert.equal(loadPromiseHost({...platform,process:processObject}).reason,'unsupported-native-build');assert.equal(loads,0);
});

test('actual ABI147 process declines changed build flags without loading a native module',{skip:process.versions.modules==='147'&&host.target?false:'matching Node ABI147 target required'},()=>{
 const runtime=new URL('../src/runtime/index.mjs',import.meta.url).href;
 const result=spawnSync(process.execPath,['--input-type=module','-e',`
  import Module from 'node:module';const loads=[],original=Module._extensions['.node'];Module._extensions['.node']=(module,path)=>{loads.push(path);return original(module,path)};
  const config=process.config;Object.defineProperty(process,'config',{value:{...config,variables:{...config.variables,v8_enable_pointer_compression:1}},configurable:true});
  const {createEnvironment,getObservableSupport}=await import(${JSON.stringify(runtime)}),support=getObservableSupport();
  const w=createEnvironment('<b>fallback</b>',{parser:'wasm'}).window;let error;try{createEnvironment(undefined,{parser:'wasm',observable:true})}catch(value){error=value.name}
  console.log(JSON.stringify({loads,support,text:w.document.body.textContent,observable:typeof w.Observable,error}));
 `],{encoding:'utf8'});
 assert.equal(result.status,0,result.stderr);const value=JSON.parse(result.stdout);assert.deepEqual(value.loads,[]);assert.equal(value.support.reason,'unsupported-native-build');assert.equal(value.observable,'undefined');assert.equal(value.text,'fallback');assert.equal(value.error,'NotSupportedError');
});

test('older ABI fallback keeps its unavailable-payload result without querying new flags',()=>{
 let reads=0,loads=0;const processObject={platform:'darwin',arch:'arm64',versions:{modules:'127'}};
 Object.defineProperty(processObject,'config',{get(){reads++;throw Error('old configuration');}});
 const result=loadPromiseHost({process:processObject,fileURLToPath,URLValue:URL,isPromise:()=>true,createRequire:()=>()=>{loads++;const error=Error('absent');error.code='MODULE_NOT_FOUND';throw error;}});
 assert.equal(result.reason,'native-payload-unavailable');assert.equal(result.nodeAbi,'127');assert.equal(result.code,'MODULE_NOT_FOUND');assert.equal(reads,0);assert.equal(loads,1);
});
