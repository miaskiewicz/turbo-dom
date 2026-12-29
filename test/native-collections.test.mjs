import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,cpSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {pathToFileURL,fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {createEnvironment,getCollectionHostSupport} from '../src/runtime/index.mjs';
import {collectionHost} from '../src/runtime/collection-host.mjs';
import {liveHTMLCollection,isNativeHTMLCollection} from '../src/runtime/collections.mjs';
const host=collectionHost(),native={skip:host.available?false:'Native collection prototype unavailable: '+host.reason};
const runtime=new URL('../src/runtime/index.mjs',import.meta.url).href,loader=new URL('../src/runtime/collection-host.mjs',import.meta.url).href;
const run=code=>{const child=spawnSync(process.execPath,['--input-type=module','-e',code],{encoding:'utf8'});assert.equal(child.status,0,child.stderr);return JSON.parse(child.stdout);};
const normalize=value=>JSON.parse(JSON.stringify(value));
test('native collection auto default is scoped and explicit JS remains available',()=>{
 const support=getCollectionHostSupport();assert.equal(Object.isFrozen(support),true);assert.equal(support.available,host.available);assert.equal(Object.hasOwn(support,'create'),false);assert.equal(Object.hasOwn(support,'isNative'),false);
 if(process.env.TURBO_DOM_COLLECTION_HOST_REQUIRED==='1')assert.equal(support.available,true,JSON.stringify(support));
 assert.throws(()=>createEnvironment(undefined,{collectionBackend:'bogus'}),TypeError);
 const env=createEnvironment('<i></i>',{collectionBackend:'js'});assert.equal(env.document.children.length,1);assert.equal(liveHTMLCollection(()=>[]).length,0);
 if(host.available){assert.equal(host.isNative(env.document.children),false);assert.equal(isNativeHTMLCollection(createEnvironment('<i></i>').document.children),true);}
});
test('all seventy-two native property cases match the recorded Chrome and current Web IDL profiles',native,()=>{
 const probe=readFileSync(new URL('../scripts/native-collection-platform-v2-probe.js',import.meta.url),'utf8');
 const control=JSON.parse(readFileSync(new URL('./fixtures/native-collection-platform-chrome158-v2.json',import.meta.url)));
 assert.equal(createHash('sha256').update(probe).digest('hex'),control.probeSha256);assert.equal(control.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
 for(const domConformance of ['spec','chrome-158']){
  const env=createEnvironment('<body>',{collectionBackend:'native',domConformance}),expected=structuredClone(control.result);
  if(domConformance==='spec'){
   for(const row of expected.rows)if(['0','99','named'].includes(row.key)&&['reflectSet','reflectDefine'].includes(row.operation))row.result.value=false;
   for(const row of expected.receiverRows){if(row.key==='0'){row.result.value=false;row.receiverOwn=null;row.receiverValue=row.kind==='derived'?'i#named':null;}if(row.key==='named'){row.result.value=true;row.receiverOwn={value:5,writable:true,enumerable:true,configurable:true};row.receiverValue=5;}}
   for(const row of expected.definitionRows){if(row.operation==='reflect'&&['0','99','named'].includes(row.key))row.result.value=false;if(row.key==='length'){row.result=row.operation==='reflect'?{value:false}:{error:'TypeError',genuine:true};row.after=null;}}
  }
  try{assert.deepEqual(normalize(new Function('globalThis','return '+probe)(env.window)),expected);}finally{env.reset();}
 }
});
test('native named policy, adoption and live attribute changes preserve private ownership',native,()=>{
 const probe=readFileSync(new URL('../scripts/htmlcollection-named-properties-probe.js',import.meta.url),'utf8'),control=JSON.parse(readFileSync(new URL('./fixtures/htmlcollection-named-properties-chrome158-v2.json',import.meta.url))).result;
 for(const domConformance of ['chrome-158','spec']){
  const env=createEnvironment('<body>',{collectionBackend:'native',domConformance});
  const expected=domConformance==='spec'?{...control,inheritedSet:true,inheritedOwn:true,inheritedValue:'own',looseInherited:[true,'own'],strictInherited:[true,'own'],private:[false,true,'own',0]}:control;
  assert.deepEqual(new Function('globalThis','return '+probe)(env.window),expected);
 }
 const chrome=createEnvironment('<body>',{collectionBackend:'native'}),spec=createEnvironment('<body>',{collectionBackend:'native',domConformance:'spec'}),root=chrome.document.createElement('main');root.innerHTML='<i id="named"></i>';const list=root.children,item=list[0];
 Object.defineProperty(item,'ownerDocument',{get(){throw Error('guest owner')},configurable:true});
 for(const [doc,allowed]of [[spec.document,true],[chrome.document,false]]){doc.adoptNode(root);const derived=Object.create(list);assert.equal(Reflect.set(derived,'named','own'),allowed);assert.equal(Object.hasOwn(derived,'named'),allowed);}
 item.id='renamed';assert.equal(list.named,undefined);assert.equal(list.renamed,item);assert.equal(Reflect.deleteProperty(list,'missing'),true);assert.equal(Reflect.deleteProperty(list,99),true);
 Object.setPrototypeOf(list,null);assert.equal(list.renamed,item);assert.ok(Reflect.ownKeys(list).includes('renamed'));
});
test('native constructors, wrappers and binding exports have genuine brands',native,()=>{
 const nativeEnv=createEnvironment('<body><i></i></body>',{collectionBackend:'native'}),plain=createEnvironment('<body>',{collectionBackend:'js'}),w=nativeEnv.window,c=nativeEnv.document.body.children;
 assert.equal(host.isNative(c),true);assert.equal(isNativeHTMLCollection(c),true);for(const fake of [{},null,Object.create(w.HTMLCollection.prototype),new Proxy(c,{})])assert.equal(host.isNative(fake),false);
 assert.equal(host.isNative(plain.document.children),false);assert.equal(c instanceof w.HTMLCollection,true);assert.equal(Object.getPrototypeOf(c),w.HTMLCollection.prototype);
 const length=Object.getOwnPropertyDescriptor(w.HTMLCollection.prototype,'length').get;
 assert.throws(()=>Reflect.apply(length,{},[]),TypeError);assert.throws(()=>host.create(5,()=>{}),TypeError);assert.throws(()=>host.create({},5),TypeError);
 const prototype={marker:1},raw=host.create(prototype,()=>undefined);assert.equal(host.isNative(raw),true);assert.equal(isNativeHTMLCollection(raw),false);assert.equal(raw.marker,1);assert.equal(Reflect.setPrototypeOf(raw,raw),false);
});
test('real own expandos, native reentry and reset remain coherent',native,()=>{
 const env=createEnvironment('<body><i id="named"></i></body>',{collectionBackend:'native'}),list=env.document.body.children;
 const own={value:7,writable:false,enumerable:true,configurable:false};Object.defineProperty(list,'ordinary',own);assert.deepEqual(Object.getOwnPropertyDescriptor(list,'ordinary'),own);assert.equal(Reflect.set(list,'ordinary',8),false);assert.equal(Reflect.deleteProperty(list,'ordinary'),false);
 let calls=0;Object.defineProperty(list,'reenter',{configurable:true,get(){calls++;env.document.body.appendChild(env.document.createElement('b'));return list.length;}});assert.equal(list.reenter,2);assert.equal(calls,1);assert.equal(list.length,2);
 const symbol=Symbol();list[symbol]=3;assert.equal(list[symbol],3);assert.equal(delete list[symbol],true);assert.equal(delete list.reenter,true);
 env.reset('<body><em></em></body>');assert.equal(host.isNative(env.document.body.children),true);assert.equal(env.document.body.children[0].localName,'em');
});
test('default WASM path never discovers the optional collection addon',()=>{
 const value=run(`import Module from 'node:module';const loads=[],old=Module._extensions['.node'];Module._extensions['.node']=(m,p)=>{loads.push(p);return old(m,p)};const{createEnvironment}=await import(${JSON.stringify(runtime)});for(const domConformance of ['spec','chrome-158']){const e=createEnvironment('<b>wasm</b>',{parser:'wasm',domConformance});if(e.document.body.children.length!==1)throw Error('DOM broken')}console.log(JSON.stringify(loads));`);assert.deepEqual(value,[]);
});
test('absent native payload refuses explicit native backend while keeping WASM usable',()=>{
 const child=spawnSync(process.execPath,['--no-addons','--input-type=module','-e',`const{createEnvironment,getCollectionHostSupport}=await import(${JSON.stringify(runtime)});const e=createEnvironment('<b>wasm</b>',{parser:'wasm'});let error;try{createEnvironment('<body>',{parser:'wasm',collectionBackend:'native'})}catch(x){error=x.message}console.log(JSON.stringify({support:getCollectionHostSupport(),text:e.document.body.textContent,error}));`],{encoding:'utf8'});assert.equal(child.status,0,child.stderr);const value=JSON.parse(child.stdout);assert.equal(value.support.available,false);assert.equal(value.text,'wasm');assert.equal(value.error,'Native collection backend unavailable');
 const dir=mkdtempSync(join(tmpdir(),'collection-host-absent-'));try{cpSync(new URL('../src/runtime/',import.meta.url),join(dir,'src/runtime'),{recursive:true});assert.deepEqual(run(`const{getCollectionHostSupport}=await import(${JSON.stringify(pathToFileURL(join(dir,'src/runtime/collection-host.mjs')).href)});console.log(JSON.stringify(getCollectionHostSupport()));`),{available:false,reason:host.target?'native-payload-unavailable':host.reason});}finally{rmSync(dir,{recursive:true,force:true});}
});
test('unsupported targets and untrusted addon metadata fail closed without getter calls',()=>{
 const value=run(`import Module from 'node:module';const old=Module._load;Module._load=function(name,...args){if(name==='node:process')return {platform:'unsupported',arch:'arm64',versions:{modules:'147'}};return Reflect.apply(old,this,[name,...args])};const{getCollectionHostSupport}=await import(${JSON.stringify(loader)});console.log(JSON.stringify(getCollectionHostSupport()));`);assert.deepEqual(value,{available:false,reason:'prototype-target-unavailable'});
 for(const mutation of [`Object.create(null)`,`Object.defineProperty({},'apiVersion',{get(){reads++;throw Error('getter')}})`,`Object.freeze({apiVersion:1,nodeModuleVersion:147,create(){},isNative(){}})`,`Object.freeze({apiVersion:999,nodeModuleVersion:147,create(){},isNative(){}})`,`Object.freeze({apiVersion:2,nodeModuleVersion:146,create(){},isNative(){}})`,`Object.freeze({apiVersion:2,nodeModuleVersion:147,create:5,isNative(){}})`,`Object.freeze({apiVersion:2,nodeModuleVersion:147,create(){},isNative:5})`,`{apiVersion:2,nodeModuleVersion:147,create(){},isNative(){}}`]){
  const got=run(`import Module from 'node:module';let reads=0;const old=Module._load;Module._load=function(name,...args){if(name.includes('collection-host.node'))return ${mutation};return Reflect.apply(old,this,[name,...args])};const{getCollectionHostSupport}=await import(${JSON.stringify(loader)});console.log(JSON.stringify({support:getCollectionHostSupport(),reads}));`);assert.deepEqual(got,{support:{available:false,reason:host.target?'native-api-invalid':host.reason},reads:0});
 }
});
test('bare V8 imports the collection loader without importing Node builtins',()=>{
 const source=fileURLToPath(new URL('../src/runtime/collection-host.mjs',import.meta.url));
 const code=`import vm from 'node:vm';import fs from 'node:fs';import{pathToFileURL,fileURLToPath}from'node:url';const context=vm.createContext({}),modules=new Map(),dynamic=[];function load(url){if(modules.has(url))return modules.get(url);const m=new vm.SourceTextModule(fs.readFileSync(fileURLToPath(url),'utf8'),{context,identifier:url,initializeImportMeta(meta){meta.url=url},importModuleDynamically(name){dynamic.push(name);throw Error('No Node')}});modules.set(url,m);return m}const entry=load(pathToFileURL(${JSON.stringify(source)}).href);await entry.link((name,from)=>{if(!name.startsWith('.'))throw Error('staticbuiltin');return load(new URL(name,from.identifier).href)});await entry.evaluate();console.log(JSON.stringify({support:entry.namespace.getCollectionHostSupport(),dynamic}));`;
 const child=spawnSync(process.execPath,['--experimental-vm-modules','--input-type=module','-e',code],{encoding:'utf8'});assert.equal(child.status,0,child.stderr);assert.deepEqual(JSON.parse(child.stdout),{support:{available:false,reason:'non-node-host'},dynamic:['node:module']});
});
test('native enumeration rejects malformed callback keys before V8 consumes them',native,()=>{
 for(const keys of [['0'],[-1],[1.5],[4294967295],[Symbol('bad')],new Proxy([],{})]){
  const raw=host.create(null,operation=>operation==='indices'?keys:operation==='names'?[]:undefined);
  assert.throws(()=>Object.keys(raw),TypeError);
 }
 for(const names of [[1],[Symbol('bad')]]){const raw=host.create(null,operation=>operation==='indices'?[]:operation==='names'?names:undefined);assert.throws(()=>Reflect.ownKeys(raw),TypeError);}
 const env=createEnvironment('<p></p>',{collectionBackend:'native'}),list=env.document.getElementsByTagName('p');list.future=1;list[0].id='future';
 assert.deepEqual(Object.keys(list),['0','future']);assert.deepEqual(Reflect.ownKeys(list),['0','future']);assert.equal(list.future,1);assert.equal(Reflect.defineProperty(list,'future',{value:2,configurable:false}),true);assert.equal(list.future,2);
 const query=host.create(null,operation=>operation==='query'?1:undefined);assert.throws(()=>('x'in query),TypeError);
 const descriptor=host.create(null,operation=>operation==='descriptor'?1:undefined);assert.throws(()=>Object.getOwnPropertyDescriptor(descriptor,'x'),TypeError);
 const mutation=host.create(null,operation=>operation==='set'||operation==='define'||operation==='delete'?1:undefined);assert.throws(()=>Reflect.set(mutation,'x',1),TypeError);assert.throws(()=>Reflect.defineProperty(mutation,'x',{value:1}),TypeError);assert.throws(()=>Reflect.deleteProperty(mutation,'x'),TypeError);
 const fault={identity:true},throwing=host.create(null,()=>{throw fault});assert.throws(()=>throwing.x,error=>error===fault);
});
test('live native wrappers survive actual GC and worker environments cleanly exit',native,async()=>{
 const script=`const{createEnvironment}=await import(${JSON.stringify(runtime)});const{isNativeHTMLCollection}=await import(${JSON.stringify(new URL('../src/runtime/collections.mjs',import.meta.url).href)});let items=[];for(let i=0;i<100;i++){const e=createEnvironment('<p></p>',{collectionBackend:'native'});items.push(e.document.getElementsByTagName('p'))}for(let i=0;i<3;i++)globalThis.gc();if(items.some(c=>c.length!==1||!isNativeHTMLCollection(c)))throw Error('live native wrapper lost');items=null;for(let i=0;i<3;i++)globalThis.gc();console.log(JSON.stringify({live:100,gcCalls:6}));`;
 const child=spawnSync(process.execPath,['--expose-gc','--input-type=module','-e',script],{encoding:'utf8'});assert.equal(child.status,0,child.stderr);assert.deepEqual(JSON.parse(child.stdout),{live:100,gcCalls:6});
 const {Worker}=await import('node:worker_threads');
 for(let i=0;i<4;i++)await new Promise((resolve,reject)=>{
  const source=`const{parentPort}=require('node:worker_threads');(async()=>{const{createEnvironment}=await import(${JSON.stringify(runtime)});const{isNativeHTMLCollection}=await import(${JSON.stringify(new URL('../src/runtime/collections.mjs',import.meta.url).href)});const e=createEnvironment('<p></p>',{collectionBackend:'native'});parentPort.postMessage({length:e.document.children.length,native:isNativeHTMLCollection(e.document.children)})})();`;
  const worker=new Worker(source,{eval:true});let observed;worker.once('message',value=>{observed=value});worker.once('error',reject);worker.once('exit',code=>{try{assert.equal(code,0);assert.deepEqual(observed,{length:1,native:true});resolve()}catch(error){reject(error)}});
 });
});

test('dropped native wrappers and documents do not remain in V8 template caches',native,()=>{
 const code=`const{createEnvironment}=await import(${JSON.stringify(runtime)});const make=(backend,n)=>{const refs=[];for(let i=0;i<n;i++){const e=createEnvironment('<body><i id="x"></i></body>',{collectionBackend:backend});refs.push({collection:new WeakRef(e.document.body.children),document:new WeakRef(e.document)});}return refs;};const collect=async()=>{for(let i=0;i<60;i++){await new Promise(r=>setImmediate(r));global.gc()}};const alive=refs=>({collections:refs.flatMap((r,i)=>r.collection.deref()===undefined?[]:[i]),documents:refs.flatMap((r,i)=>r.document.deref()===undefined?[]:[i])});const plain=make('js',100);await collect();const js=alive(plain);const first=make('native',100);await collect();const nativeBefore=alive(first);const second=make('native',1000);await collect();console.log(JSON.stringify({js,nativeBefore,nativeAfter:alive(first),laterNative:alive(second)}));`;
 const child=spawnSync(process.execPath,['--expose-gc','--input-type=module','-e',code],{encoding:'utf8',timeout:20000});assert.equal(child.status,0,child.stderr);const empty={collections:[],documents:[]};assert.deepEqual(JSON.parse(child.stdout),{js:empty,nativeBefore:empty,nativeAfter:empty,laterNative:empty});
});

test('auto backend follows explicit parser switches even when HTML hits the parse cache',native,()=>{
 const states=[];for(const parser of ['native','wasm','auto','wasm','native']){const e=createEnvironment('<body><i/></body>',{parser});states.push(isNativeHTMLCollection(e.document.children));}assert.deepEqual(states,[true,false,true,false,true]);
});

test('native backend module metadata and fake wrapper returns cannot fabricate admission',native,()=>{
 for(const forged of [`{}`,`Object.defineProperty({},'createHTMLCollection',{get(){reads++;throw Error('getter')}})`,`{createHTMLCollection(){return {}}}`]){
  const value=run(`import Module from 'node:module';let reads=0;const old=Module._load;Module._load=function(name,...args){if(name==='./native-htmlcollection.cjs')return ${forged};return Reflect.apply(old,this,[name,...args])};const{getCollectionHostSupport}=await import(${JSON.stringify(loader)});console.log(JSON.stringify({support:getCollectionHostSupport(),reads}));`);assert.deepEqual(value,{support:{available:false,reason:'native-api-invalid'},reads:0});
 }
 const value=run(`import Module from 'node:module';const old=Module._load;Module._load=function(name,...args){if(name==='./native-htmlcollection.cjs')return Object.defineProperty({},'createHTMLCollection',{value:()=>({})});return Reflect.apply(old,this,[name,...args])};const{createEnvironment}=await import(${JSON.stringify(runtime)});let error;try{createEnvironment('<body>',{collectionBackend:'native'}).document.children}catch(e){error=e.message}console.log(JSON.stringify({error}));`);assert.equal(value.error,'Native collection factory returned a non-native wrapper');
});

test('cached auto selection failure keeps the parsed JS/WASM DOM usable',()=>{
 const value=run(`import Module from 'node:module';const{createEnvironment}=await import(${JSON.stringify(runtime)});const{setParserMode}=await import(${JSON.stringify(new URL('../src/runtime/parser.mjs',import.meta.url).href)});const{isNativeHTMLCollection}=await import(${JSON.stringify(new URL('../src/runtime/collections.mjs',import.meta.url).href)});createEnvironment('<body><i/></body>',{parser:'wasm'});const old=Module._load;Module._load=function(name,...args){if(name==='../../index.js'||name==='../../pkg/turbo_dom_parser.js')throw Error('parser now unavailable');return Reflect.apply(old,this,[name,...args])};setParserMode('auto');const env=createEnvironment('<body><i/></body>');console.log(JSON.stringify({length:env.document.body.children.length,native:isNativeHTMLCollection(env.document.children)}));`);assert.deepEqual(value,{length:1,native:false});
});

test('explicit JS fallback retains live keys, named visibility and ordinary properties in both profiles',()=>{
 for(const domConformance of ['spec','chrome-158']){
  const env=createEnvironment('<body><i id="x"></i><b name="y"></b></body>',{collectionBackend:'js',domConformance}),list=env.document.body.children,first=list[0],symbol=Symbol('own');
  assert.equal(isNativeHTMLCollection(list),false);assert.deepEqual(Reflect.ownKeys(list),['0','1','x','y']);assert.equal('x'in list,true);assert.equal('missing'in list,false);assert.equal('toString'in list,true);assert.equal(Symbol.iterator in list,true);
  list.extra='own';list[symbol]=3;assert.deepEqual(Reflect.ownKeys(list),domConformance==='spec'?['0','1','x','y','extra',symbol]:['0','1','extra',symbol,'x','y']);assert.deepEqual(Object.keys(list),['0','1','extra']);
  const child=Object.create(list);assert.equal(Reflect.set(child,'x','own'),domConformance==='spec');assert.equal(list.x,first);
  assert.equal(delete list.extra,true);assert.equal(delete list[symbol],true);env.document.body.appendChild(env.document.createElement('em'));assert.equal(list.length,3);assert.equal(list.item(2).localName,'em');
 }
});
