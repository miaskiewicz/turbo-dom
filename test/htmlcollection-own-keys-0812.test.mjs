import {test}from'node:test';import assert from'node:assert/strict';import{readFileSync}from'node:fs';import{createHash}from'node:crypto';
import{createEnvironment}from'../src/runtime/index.mjs';import{liveHTMLCollection,isNativeHTMLCollection}from'../src/runtime/collections.mjs';
const source=readFileSync(new URL('./fixtures/htmlcollection-own-keys-0812-control.js',import.meta.url),'utf8'),probe=new Function('return '+source)();
const chrome=JSON.parse(readFileSync(new URL('./fixtures/htmlcollection-own-keys-0812-chrome158.json',import.meta.url))),strict=JSON.parse(readFileSync(new URL('./fixtures/htmlcollection-own-keys-spec-preservation-0812.json',import.meta.url)));
assert.equal(createHash('sha256').update(source).digest('hex'),chrome.fixtureSha256);assert.equal(strict.fixtureSha256,chrome.fixtureSha256);
for(const parser of ['native','wasm']){
 test(`${parser} JS Chrome enumeration matches all27 independent rows`,()=>{const env=createEnvironment('<body>',{parser,collectionBackend:'js',domConformance:'chrome-158'});assert.equal(isNativeHTMLCollection(env.document.children),false);const result=probe(env.document);assert.equal(result.includes('symbol:undefined'),false);assert.deepEqual(JSON.parse(result),chrome.result);});
 test(`${parser} JS strict enumeration preserves all27 baseline rows`,()=>{const env=createEnvironment('<body>',{parser,collectionBackend:'js',domConformance:'spec'});assert.deepEqual(JSON.parse(probe(env.document)),strict.result);});
}
test('genuine NodeList and ownerless HTMLCollection keep their respective rules',()=>{
 const{document}=createEnvironment('<body><i id="0"></i>',{parser:'wasm',domConformance:'spec'}),symbol=Symbol('own');
 const nodes=document.body.childNodes;Object.defineProperty(nodes,'fresh',{value:1});Object.defineProperty(nodes,symbol,{value:2});assert.deepEqual(Reflect.ownKeys(nodes),['0','fresh',symbol]);
 const list=liveHTMLCollection(()=>[document.body.firstChild]);Object.defineProperty(list,'fresh',{value:1});assert.deepEqual(Reflect.ownKeys(list),['0','fresh']);
});
test('new private owner policy follows adoption without consulting public getters',()=>{
 const a=createEnvironment('<body>',{parser:'wasm',domConformance:'chrome-158'}),b=createEnvironment('<body>',{parser:'wasm',domConformance:'spec'}),root=a.document.createElement('main');root.innerHTML='<i id="named"></i>';
 const items=[root.firstChild],list=liveHTMLCollection(()=>items,root);Object.defineProperty(list,'fresh',{value:5});let reads=0;Object.defineProperty(root,'ownerDocument',{get(){reads++;throw Error('guest');}});
 assert.deepEqual(Reflect.ownKeys(list),['0','fresh','named']);b.document.adoptNode(root);assert.deepEqual(Reflect.ownKeys(list),['0','named','fresh']);a.document.adoptNode(root);assert.deepEqual(Reflect.ownKeys(list),['0','fresh','named']);assert.equal(reads,0);
});
test('captured key intrinsics ignore poisoned guest helpers',()=>{
 const{document}=createEnvironment('<body><i id="named"></i>',{parser:'wasm'}),list=document.body.children,own=Reflect.ownKeys,has=Object.hasOwn,reflectHas=Reflect.has;let calls=0;
 Object.defineProperty(list,'fresh',{value:5});
 try{Object.hasOwn=Reflect.has=()=>{calls++;throw Error('guest');};assert.deepEqual(own(list),['0','fresh','named']);assert.equal(calls,0);}finally{Object.hasOwn=has;Reflect.has=reflectHas;}
});

test('qualified native Chrome matches all27 original raw enumeration rows',()=>{
 const env=createEnvironment('<body>',{parser:'native',collectionBackend:'native',domConformance:'chrome-158'});assert.equal(isNativeHTMLCollection(env.document.children),true);assert.deepEqual(JSON.parse(probe(env.document)),chrome.result);
});
test('native strict still filters prototype names and admits a null prototype',()=>{
 const{document}=createEnvironment('<body><i id="named"></i><b id="second"></b>',{parser:'native',collectionBackend:'native',domConformance:'spec'}),list=document.body.children;
 const proto=Object.create(Object.getPrototypeOf(list));Object.defineProperty(proto,'named',{value:1});Object.setPrototypeOf(list,proto);assert.deepEqual(Reflect.ownKeys(list),['0','1','second']);
 Object.setPrototypeOf(list,null);assert.deepEqual(Reflect.ownKeys(list),['0','1','named','second']);
});
