import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
import {isNativeHTMLCollection} from '../src/runtime/collections.mjs';
const probe=readFileSync(new URL('../scripts/native-collection-platform-v2-probe.js',import.meta.url),'utf8');
const control=JSON.parse(readFileSync(new URL('./fixtures/native-collection-platform-chrome158-v2.json',import.meta.url)));
const normalize=value=>JSON.parse(JSON.stringify(value));
test('JS and WASM standard readonly mutations follow the full pinned readonly cases',()=>{
 assert.equal(createHash('sha256').update(probe).digest('hex'),control.probeSha256);
 for(const parser of ['native','wasm']) {
  const env=createEnvironment('<body>',{parser,collectionBackend:'js',domConformance:'spec'});
  assert.equal(isNativeHTMLCollection(env.document.children),false);
  const actual=normalize(new Function('globalThis','return '+probe)(env.window));
  const expected=structuredClone(control.result.rows.slice(0,24));
  for(const row of expected)if(['reflectSet','reflectDefine'].includes(row.operation))row.result.value=false;
  assert.deepEqual(actual.rows.slice(0,24),expected);
 }
});
test('fallback keeps ordinary descriptors, receiver writes and live owner policy',()=>{
 for(const parser of ['native','wasm']) {
  const spec=createEnvironment('<body>',{parser,collectionBackend:'js',domConformance:'spec'});
  const chrome=createEnvironment('<body>',{parser,collectionBackend:'js'});
  const root=spec.document.createElement('main');root.innerHTML='<i id="named"></i>';const list=root.children,item=list[0];
  Object.defineProperty(root,'ownerDocument',{get(){throw Error('guest owner')},configurable:true});
  assert.equal(Reflect.set(list,'99',5),false);assert.throws(()=>{list[99]=5},TypeError);delete root.ownerDocument;
  for(const receiver of [{},Object.create(list)]){assert.equal(Reflect.set(list,'99',7,receiver),true);assert.equal(receiver[99],7);assert.equal(Reflect.set(list,'0',9,receiver),false);}
  assert.equal(Reflect.defineProperty(list,'named',{value:4}),false);assert.throws(()=>Object.defineProperty(list,'named',{value:4}),TypeError);
  assert.equal(Reflect.set(Object.create(list),'named',8),true);
  item.id='';assert.equal(Reflect.defineProperty(list,'named',{value:11,configurable:false}),true);item.id='named';
  assert.equal(list.named,11);assert.equal(list.namedItem('named'),item);assert.equal(Reflect.defineProperty(list,'named',{value:12}),false);
  const empty=spec.document.createElement('main').children;assert.equal(Reflect.defineProperty(empty,'ordinary',{get(){return 3},configurable:true}),true);assert.equal(empty.ordinary,3);
  root.firstChild.id='length';assert.equal(Reflect.defineProperty(list,'length',{value:6}),false);
  for(const doc of [chrome.document,spec.document]){doc.adoptNode(root);assert.equal(Reflect.set(list,'99',1),doc===chrome.document);}
  assert.equal(Reflect.set(list,'-1',4),true);assert.equal(list['-1'],4);assert.equal(Reflect.set(list,'4294967295',5),true);assert.equal(list['4294967295'],5);
  assert.equal(Reflect.set(spec.document.body.childNodes,'99',5),true);
 }
});
test('Chrome fallback retains quiet writes and its stated strict-call gap',()=>{
 const env=createEnvironment('<body><i id="named"></i>',{parser:'wasm',collectionBackend:'js'}),list=env.document.body.children;
 assert.equal(Reflect.set(list,'0',3),true);assert.doesNotThrow(()=>{list[0]=3});assert.equal(list[0].localName,'i');
 assert.equal(Reflect.defineProperty(list,'named',{value:5}),true);assert.equal(list.named,5);
});
