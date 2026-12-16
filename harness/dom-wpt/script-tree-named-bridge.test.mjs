import {test} from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {createEnvironment} from '../../src/runtime/index.mjs';
import {SCRIPT_TREE_NAMED_SOURCE as file,stageScriptTreeNamedGlobals,scriptTreeNativeNamedStage,scriptTreeStage} from './next50-script-tree.mjs';
const fixture='<body><div id=container><div id=target></div></div></body>';
for(const mode of ['chrome-158','spec']){
 test(`script-tree bridge delegates live reads and writes in ${mode}`,()=>{
  const env=createEnvironment(fixture,{domConformance:mode}),w=env.window,d=env.document,context=vm.createContext({window:w,document:d});
  try{
   stageScriptTreeNamedGlobals(file,context,w,d);
   const target=w.target;
   assert.equal(vm.runInContext('target===window.target',context),true);
   assert.equal(Object.hasOwn(w,'target'),false);
   target.id='changed';assert.equal(context.target,undefined);target.id='target';
   target.remove();assert.equal(context.target,undefined);d.body.append(target);assert.equal(context.target,target);
   const duplicate=d.body.appendChild(d.createElement('div'));duplicate.id='target';
   const collection=w.target;assert.equal(context.target,collection);assert.equal(collection.length,2);
   target.remove();assert.equal(context.target,duplicate);assert.equal(collection.length,1);
   context.marker={};vm.runInContext('target=marker',context);assert.equal(w.target,context.marker);
   delete w.target;assert.equal(context.target,duplicate);
  }finally{env.reset();}
 });
 test(`script-tree bridge rejects collisions and forged pairs in ${mode}`,()=>{
  const env=createEnvironment(fixture,{domConformance:mode}),w=env.window,d=env.document;
  try{
   assert.throws(()=>stageScriptTreeNamedGlobals(file,{target:w.target},w,d),/collision/);
   const duplicate=d.body.appendChild(d.createElement('p'));duplicate.id='target';
   assert.throws(()=>stageScriptTreeNamedGlobals(file,{},w,d),/collision/);duplicate.remove();
   Object.defineProperty(w,'target',{value:d.getElementById('target'),configurable:true});
   assert.throws(()=>stageScriptTreeNamedGlobals(file,{},w,d),/collision/);delete w.target;
   const proto=Object.getPrototypeOf(w);Object.defineProperty(proto,'target',{value:d.getElementById('target'),configurable:true});
   try{assert.throws(()=>stageScriptTreeNamedGlobals(file,{},w,d),/collision/);}finally{delete proto.target;}
   let traps=0;const forged=new Proxy(w,{get(){traps++;throw Error('forged');}});
   assert.throws(()=>stageScriptTreeNamedGlobals(file,{},forged,d),/Invalid/);assert.equal(traps,0);
   const fakeDocument={defaultView:w};assert.throws(()=>stageScriptTreeNamedGlobals(file,{},w,fakeDocument),/Invalid/);
   assert.equal(stageScriptTreeNamedGlobals('dom/nodes/remove-unscopable.html',{},forged,fakeDocument),undefined);
  }finally{env.reset();}
 });
}
test('native stage validates inherited names without installing fixture bindings',()=>{
 const source=scriptTreeNativeNamedStage(file);
 assert.equal(source.includes('defineProperty'),false);
 assert.equal(scriptTreeNativeNamedStage('dom/nodes/remove-unscopable.html'),'');
 assert.equal(scriptTreeStage(file).includes('getElementById'),false);
 assert.equal(scriptTreeStage(file).includes('defineProperty'),false);
});
