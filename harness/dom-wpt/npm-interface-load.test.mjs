import {test} from 'node:test';
import assert from 'node:assert/strict';
import {INTERFACE_OBJECTS,npmLoadFactory} from './cohorts/interface-objects.mjs';

test('interface fixture retains its load event after Event deletion or replacement',()=>{
 for(const replace of [false,true]) {
  const window={Event:class Event {constructor(type){this.type=type}}};
  const event=npmLoadFactory(INTERFACE_OBJECTS,window);delete window.Event;
  if(replace) window.Event=class {constructor(){throw Error('replaced')}};
  assert.equal(event().type,'load');
 }
});
test('missing initial Event remains a host error',()=>{
 assert.throws(()=>npmLoadFactory(INTERFACE_OBJECTS,{}),TypeError);
});
test('other fixtures retain their late load constructor and errors',()=>{
 const window={Event:class Event {constructor(type){this.type=type}}};
 const event=npmLoadFactory('dom/events/other.html',window);
 window.Event=class {constructor(){throw Error('late constructor')}};
 assert.throws(event,/late constructor/);
});

test('real WPT harness records missing Event after load is precreated',{skip:!process.env.WPT_ROOT,timeout:10000},async()=>{
 const {readFileSync}=await import('node:fs');const {createHash}=await import('node:crypto');const vm=await import('node:vm');
 const {createEnvironment}=await import('../../src/runtime/index.mjs');const {INTERFACE_OBJECTS_RESOURCES}=await import('./cohorts/interface-objects.mjs');
 const root=process.env.WPT_ROOT,files={};for(const [path,expected] of Object.entries(INTERFACE_OBJECTS_RESOURCES)){const bytes=readFileSync(`${root}/${path}`);assert.equal(createHash('sha256').update(bytes).digest('hex'),expected);files[path]=bytes.toString('utf8');}
 const env=createEnvironment(files[INTERFACE_OBJECTS]),sandbox={};try {
  const load=npmLoadFactory(INTERFACE_OBJECTS,env.window);
  for(const key of env.globalKeys) if(typeof key==='string') {try {sandbox[key]=env.window[key];}catch{}}
  const context=vm.createContext(sandbox);context.window=context.self=context.parent=context.top=context.globalThis=env.window;Object.assign(context,{setTimeout:(...args)=>{const timer=setTimeout(...args);timer.unref();return timer;},clearTimeout,setInterval,clearInterval,console});
  vm.runInContext(files['resources/testharness.js'],context,{timeout:5000});
  for(const key of Object.getOwnPropertyNames(env.window)) if(!(key in context)) {try {context[key]=env.window[key];}catch{}}
  const results=[];let complete=null;
  context.add_result_callback(t=>results.push({name:t.name,status:t.status}));context.add_completion_callback((_,s)=>{complete=s.status});
  assert.equal(delete env.window.Event,true);
  for(const [,attrs,inline] of files[INTERFACE_OBJECTS].matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)) if(!/\bsrc\s*=/i.test(attrs)) vm.runInContext(inline,context,{timeout:5000});
  env.window.dispatchEvent(load());
  for(let i=0;i<20 && complete===null;i++) await new Promise(resolve=>setTimeout(resolve,10));
  assert.equal(complete,0);assert.equal(results.length,23);
  assert.equal(results.find(row=>row.name==='Should be able to delete Event.')?.status,1);
 } finally {env.reset();}
});
