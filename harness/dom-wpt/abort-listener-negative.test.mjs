import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { createEnvironment } from '../../src/runtime/index.mjs';
import { gitBlobHash, REVIEWED_ASYNC_BLOBS } from './generated-window.mjs';
import { HOST_ABORT_BLOB } from './cohorts/npm-window-events.mjs';

const cases=[
 {file:'dom/abort/event.any.js', name:'the abort event should have the right properties', marker:'test(t => {',
  sabotage:`AbortController=class {constructor(){this.signal={set onabort(v){}}} abort(){}};`, hash:HOST_ABORT_BLOB},
 {file:'dom/abort/AbortSignal.any.js', name:'signal returned by AbortSignal.abort() should not fire abort event', marker:'async_test(t => {',
  sabotage:`AbortSignal=class {static abort(){return {aborted:true,addEventListener(){},set onabort(v){}}}};`, hash:REVIEWED_ASYNC_BLOBS['dom/abort/AbortSignal.any.js']},
];
test('exact abort subtests can pass when callbacks are dropped',{skip:!process.env.WPT_ROOT,timeout:10000},async()=>{
 const harness=readFileSync(process.env.WPT_ROOT+'/resources/testharness.js','utf8');
 for(const c of cases){
  const source=readFileSync(process.env.WPT_ROOT+'/'+c.file,'utf8');assert.equal(gitBlobHash(source),c.hash);
  const tail='}, "'+c.name+'");', end=source.indexOf(tail)+tail.length,start=source.lastIndexOf(c.marker,end);
  assert.ok(start>=0&&end>=tail.length);const snippet=source.slice(start,end);
  const env=createEnvironment('<!doctype html><body></body>'),sandbox={},timers=new Set();
  try {
   for(const key of env.globalKeys) if(typeof key==='string') try{sandbox[key]=env.window[key]}catch{}
   const context=vm.createContext(sandbox);context.window=env.window;context.self=env.window;context.globalThis=env.window;
   Object.assign(context,{setTimeout:(fn,delay,...args)=>{const id=setTimeout(fn,delay,...args);timers.add(id);return id},clearTimeout:id=>{timers.delete(id);clearTimeout(id)},setInterval,clearInterval,console});
   vm.runInContext(harness,context);for(const key of Object.getOwnPropertyNames(env.window))if(!(key in context))try{context[key]=env.window[key]}catch{}
   context.setup({explicit_done:true,output:false});const results=[];let finish;const done=new Promise(resolve=>{finish=resolve});
   context.add_result_callback(t=>results.push({name:t.name,status:t.status}));context.add_completion_callback(()=>finish());
   vm.runInContext(c.sabotage+snippet,context);context.done();env.window.dispatchEvent(new env.window.Event('load'));await done;
   assert.deepEqual(results,[{name:c.name,status:0}]);
  } finally {for(const id of timers)clearTimeout(id);env.reset();}
 }
});
