import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
const probe=readFileSync(new URL('../scripts/htmlcollection-named-properties-probe.js',import.meta.url),'utf8');
const control=JSON.parse(readFileSync(new URL('./fixtures/htmlcollection-named-properties-chrome158-v2.json',import.meta.url)));
const run=window=>new Function('globalThis','return '+probe)(window);
test('HTMLCollection named property surface matches the fresh pinned Chrome control',()=>{
 assert.equal(createHash('sha256').update(probe).digest('hex'),control.probeSha256);
 assert.equal(control.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
 const env=createEnvironment('<body>');try{assert.deepEqual(run(env.window),control.result)}finally{env.reset()}
});
test('spec inherited writes create own properties while visible named deletion remains rejected',()=>{
 const env=createEnvironment('<body>',{domConformance:'spec'});
 try{assert.deepEqual(run(env.window),{...control.result,inheritedSet:true,inheritedOwn:true,inheritedValue:'own',looseInherited:[true,'own'],strictInherited:[true,'own'],private:[false,true,'own',0]})}finally{env.reset()}
});
test('existing collections use the private adopted owner policy for inherited named writes',()=>{
 const chrome=createEnvironment('<body>'),spec=createEnvironment('<body>',{domConformance:'spec'});
 const root=chrome.document.createElement('main');root.innerHTML='<i id="named"></i>';const list=root.children,item=list[0];
 try{
  Object.defineProperty(item,'ownerDocument',{configurable:true,get(){throw Error('guest owner')}});
  for(const [doc,allowed] of [[chrome.document,false],[spec.document,true],[chrome.document,false]]){
   doc.adoptNode(root);const derived=Object.create(list);
   assert.equal(Reflect.set(derived,'named','own'),allowed);assert.equal(Object.hasOwn(derived,'named'),allowed);
   assert.equal(list.named,item);assert.equal(Reflect.deleteProperty(list,'named'),false);
  }
 }finally{chrome.reset();spec.reset()}
});
test('real own and prototype properties keep their ordinary descriptor behavior',()=>{
 const env=createEnvironment('<body>');const root=env.document.createElement('main');const list=root.children;
 try{
  Object.defineProperty(list,'future',{value:7,writable:false,configurable:false});root.innerHTML='<i id="future"></i>';
  assert.equal(list.future,7);assert.equal(Reflect.deleteProperty(list,'future'),false);
  assert.equal(Reflect.set(Object.create(list),'future',8),false);assert.equal(list.namedItem('future'),root.firstChild);
  const symbol=Symbol('own');assert.equal(Reflect.set(list,symbol,9),true);assert.equal(list[symbol],9);assert.equal(Reflect.deleteProperty(list,symbol),true);
  root.firstChild.id='';assert.equal(Reflect.deleteProperty(list,'missing'),true);
 }finally{env.reset()}
});
