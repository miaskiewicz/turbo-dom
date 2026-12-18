import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {AsyncLocalStorage} from 'node:async_hooks';
import {spawnSync} from 'node:child_process';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {mkdtempSync,copyFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {loadPromiseHost} from './host.mjs';
import {targetFor,processTarget} from './target.mjs';

const host=loadPromiseHost();
const native={skip:host.available?false:`No faithful native seam: ${host.reason}`};
const delay=()=>new Promise(resolve=>setImmediate(resolve));

test('capability is explicit; unsupported engines expose no reaction function',()=>{
  assert.equal(typeof host.available,'boolean');
  if(process.env.TURBO_DOM_PROMISE_HOST_REQUIRED==='1')assert.equal(host.available,true,`Required faithful seam unavailable: ${host.reason}`);
  if(!host.available) {assert.equal(host.react,undefined);assert.equal(typeof host.reason,'string');}
  else assert.equal(host.backend,'public-v8-promise-then');
});

test('sealed source Promise ignores then, constructor and species getters',native,async()=>{
  const reads=[];
  const promise=Promise.resolve(17);
  for(const key of ['then','constructor'])Object.defineProperty(promise,key,{get(){reads.push(key);throw Error(key);}});
  Object.freeze(promise);
  const seen=[];
  await host.react(promise,value=>{seen.push(value);},()=>assert.fail('rejected'));
  assert.deepEqual(seen,[17]);assert.deepEqual(reads,[]);
  const constructor={get [Symbol.species](){reads.push('species');throw Error('species');}};
  const species=Promise.resolve(18);Object.defineProperty(species,'constructor',{value:constructor});
  await host.react(species,value=>{seen.push(value);},()=>assert.fail('rejected'));
  assert.deepEqual(seen,[17,18]);assert.deepEqual(reads,[]);
});

test('pending fulfillment and rejection run once and asynchronously',native,async()=>{
  for(const rejected of [false,true]) {
    let settle;const promise=new Promise((resolve,reject)=>{settle=rejected?reject:resolve;});
    const reason={rejected},seen=[];let sync=true;
    const result=host.react(promise,value=>{assert.equal(sync,false);seen.push(['value',value]);},error=>{assert.equal(sync,false);seen.push(['error',error]);});
    settle(reason);settle('second');assert.deepEqual(seen,[]);sync=false;
    await result;assert.deepEqual(seen,[[rejected?'error':'value',reason]]);
  }
});

test('reactions preserve ordinary microtask registration order',native,async()=>{
  const order=[],promise=Promise.resolve(1);
  const result=host.react(promise,()=>{order.push('native');},()=>{});
  queueMicrotask(()=>order.push('queue'));
  const then=promise.then(()=>order.push('then'));
  await Promise.all([result,then]);
  assert.deepEqual(order,['native','queue','then']);
});

test('foreign promises and callbacks keep the callback realm',native,async()=>{
  const realm=vm.createContext({});
  const promise=vm.runInContext(`Object.defineProperty(Promise.resolve(21),'constructor',{get(){throw Error('foreign constructor')}})`,realm);
  const handler=vm.runInContext(`value=>({value,realm:Object.prototype})`,realm);
  const result=await host.react(promise,handler,()=>assert.fail('rejected'));
  assert.equal(result.value,21);
  assert.equal(result.realm,vm.runInContext('Object.prototype',realm));
});

test('invalid receivers and handler values fail without invoking guest traps',native,()=>{
  let hits=0;const thenable={get then(){hits++;throw Error('then');}};
  for(const value of [undefined,thenable,new Proxy(Promise.resolve(),{})])assert.throws(()=>host.react(value,()=>{},()=>{}),TypeError);
  assert.throws(()=>host.react(Promise.resolve(),null,()=>{}),TypeError);
  assert.throws(()=>host.react(Promise.resolve(),()=>{},null),TypeError);
  assert.equal(hits,0);
});

test('native API returns a real derived promise for thrown or rejected handlers',native,async()=>{
  const error=Error('handler error');
  await assert.rejects(host.react(Promise.resolve(),()=>{throw error;},()=>{}),reason=>reason===error);
  await assert.rejects(host.react(Promise.resolve(),()=>Promise.reject(error),()=>{}),reason=>reason===error);
  const reason={rejection:true};
  assert.equal(await host.react(Promise.reject(reason),()=>{},value=>value),reason);
});

test('AsyncLocalStorage follows each registration context',native,async()=>{
  const storage=new AsyncLocalStorage(),seen=[];
  let resolve;const promise=new Promise(done=>{resolve=done;});
  const first=storage.run('first',()=>host.react(promise,()=>{seen.push(storage.getStore());},()=>{}));
  const second=storage.run('second',()=>host.react(promise,()=>{seen.push(storage.getStore());},()=>{}));
  resolve();await Promise.all([first,second]);assert.deepEqual(seen,['first','second']);
});

test('handled source rejection does not emit a spurious unhandled rejection',native,async()=>{
  const module=new URL('./host.mjs',import.meta.url).href;
  const script=`import {loadPromiseHost} from ${JSON.stringify(module)};const {react}=loadPromiseHost();const events=[];process.on('unhandledRejection',e=>events.push(e));const reason={x:1};await react(Promise.reject(reason),()=>{},e=>{if(e!==reason)throw Error('reason mismatch')});await new Promise(r=>setImmediate(r));console.log(JSON.stringify(events));`;
  const result=spawnSync(process.execPath,['--input-type=module','-e',script],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),[]);
});

test('context-aware addon works in a worker isolate',native,async()=>{
  const module=new URL('./host.mjs',import.meta.url).href;
  const script=`const {Worker}=require('node:worker_threads');const source=${JSON.stringify(`const {parentPort}=require('node:worker_threads');(async()=>{const {loadPromiseHost}=await import(${JSON.stringify(module)});const host=loadPromiseHost();const p=Promise.resolve(5);Object.defineProperty(p,'constructor',{get(){throw Error('species')}});await host.react(p,v=>parentPort.postMessage(v),()=>{});})();`)};const w=new Worker(source,{eval:true});w.on('message',v=>console.log(v));w.on('error',e=>{console.error(e);process.exitCode=1;});`;
  const result=spawnSync(process.execPath,['-e',script],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.equal(result.stdout.trim(),'5');
});

test('non-Node host imports the proof and reports unavailable',async()=>{
  const source=fileURLToPath(new URL('./host.mjs',import.meta.url));
  const target=fileURLToPath(new URL('./target.mjs',import.meta.url));
  const script=`import vm from 'node:vm';import fs from 'node:fs';const module=new vm.SourceTextModule(fs.readFileSync(${JSON.stringify(source)},'utf8'),{importModuleDynamically(){throw Error('no Node builtins')}});await module.link(specifier=>{if(specifier!=='./target.mjs')throw Error('unexpected static import');return new vm.SourceTextModule(fs.readFileSync(${JSON.stringify(target)},'utf8'));});await module.evaluate();console.log(JSON.stringify(module.namespace.loadPromiseHost()));`;
  const result=spawnSync(process.execPath,['--experimental-vm-modules','--input-type=module','-e',script],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),{available:false,reason:'non-node-host'});
});


test('native target resolution separates ABI-adjacent libc payloads',()=>{
  const cases=[
    [{platform:'darwin',arch:'arm64'},'darwin-arm64'],
    [{platform:'darwin',arch:'x64'},'darwin-x64'],
    [{platform:'win32',arch:'x64'},'win32-x64-msvc'],
    [{platform:'linux',arch:'x64',glibc:true},'linux-x64-gnu'],
    [{platform:'linux',arch:'x64',glibc:false},'linux-x64-musl'],
    [{platform:'linux',arch:'arm64',glibc:true},'linux-arm64-gnu'],
    [{platform:'linux',arch:'arm64',glibc:false},null],
    [{platform:'linux',arch:'x64'},null],
    [{platform:'win32',arch:'arm64'},null],
  ];
  for(const [input,expected] of cases)assert.equal(targetFor(input),expected);
});


test('missing optional native payload is explicit and does not break module import',()=>{
  const dir=mkdtempSync(join(tmpdir(),'turbo-promise-missing-'));
  try {
    for(const name of ['host.mjs','target.mjs'])copyFileSync(new URL(name,import.meta.url),join(dir,name));
    const path=pathToFileURL(join(dir,'host.mjs')).href;
    const result=spawnSync(process.execPath,['--input-type=module','-e',`import {loadPromiseHost} from ${JSON.stringify(path)};console.log(JSON.stringify(loadPromiseHost()));`],{encoding:'utf8'});
    assert.equal(result.status,0,result.stderr);
    assert.deepEqual(JSON.parse(result.stdout),{available:false,reason:'native-payload-unavailable',code:'MODULE_NOT_FOUND'});
  } finally {rmSync(dir,{recursive:true,force:true});}
});


test('native initialization avoids inherited setters and handles frozen exports safely',native,()=>{
  const binary=fileURLToPath(new URL(`./payloads/promise-host.node-v${process.versions.modules}.${processTarget(process)}.node`,import.meta.url));
  const poisoned=`Object.defineProperty(Object.prototype,'apiVersion',{set(){throw Error('setter reached')},configurable:true});const binding=require(${JSON.stringify(binary)});console.log(JSON.stringify({version:binding.apiVersion,supported:binding.speciesFree}));`;
  let result=spawnSync(process.execPath,['-e',poisoned],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),{version:1,supported:true});
  for(const exports of ['Object.freeze({})',"new Proxy({},{defineProperty(){throw Error('export trap')}})"]){
    const script=`try{process.dlopen({exports:${exports}},${JSON.stringify(binary)});console.log('unexpected success')}catch(error){console.log(error.name)}`;
    result=spawnSync(process.execPath,['-e',script],{encoding:'utf8'});
    assert.equal(result.status,0,result.stderr);assert.match(result.stdout.trim(),/^(TypeError|Error)$/);
  }
});
