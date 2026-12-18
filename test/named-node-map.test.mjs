import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {isDeepStrictEqual} from 'node:util';
import {createEnvironment} from '../src/runtime/index.mjs';
const source=readFileSync(new URL('../scripts/named-node-map-probe.js',import.meta.url),'utf8');
// These rows exercise the supported read/interface/private-brand surface.
const reads=[0,1,2,3,4,5,6,7,11,12,16,17,21,22,23,24,25,26,27,28,29,30,31,32,33,35,36,38,39,40];
for(const mode of ['chrome-158','spec']){
 test(`NamedNodeMap supported read and brand controls match Chrome in ${mode}`,()=>{
  const control=JSON.parse(readFileSync(new URL('./fixtures/named-node-map-chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
  const env=createEnvironment(undefined,{domConformance:mode});
  try{const actual=new Function('globalThis',`return ${source}`)(env.window);assert.equal(actual.length,control.result.length);for(const index of reads)assert.deepEqual(actual[index],control.result[index],`control row ${index}`);const differing=[];for(let i=0;i<actual.length;i++)if(!isDeepStrictEqual(actual[i],control.result[i]))differing.push(i);assert.deepEqual(differing,[8,9,10,13,14,15,18,19,20,34,37],'retain the complete known exotic gap set');}finally{env.reset();}
 });
 test(`NamedNodeMap methods, live names and Proxy target descriptors stay real in ${mode}`,()=>{
  const env=createEnvironment(undefined,{domConformance:mode});try{
   const d=env.document,el=d.createElement('x'),map=el.attributes,P=env.window.NamedNodeMap.prototype;
   assert.throws(()=>new env.window.NamedNodeMap(),TypeError);assert.throws(()=>env.window.NamedNodeMap(),TypeError);
   const a=d.createAttributeNS('urn:a','x'),b=d.createAttributeNS('urn:b','x');a.value='a';b.value='b';map.setNamedItemNS(a);map.setNamedItemNS(b);
   assert.deepEqual(Object.getOwnPropertyNames(map),['0','1','x']);assert.equal(map.x,a);assert.equal(map.getNamedItemNS('urn:b','x'),b);assert.equal(map.removeNamedItemNS('urn:b','x'),b);
   assert.equal(map.removeNamedItem('x'),a);assert.throws(()=>map.removeNamedItem('x'),{name:'NotFoundError'});assert.throws(()=>map.removeNamedItemNS('urn:a','x'),{name:'NotFoundError'});
   assert.equal(map.item(1),null);assert.equal(map[1],undefined);assert.equal('1'in map,false);assert.equal('length'in map,true);assert.equal('x'in map,false);
   const sym=Symbol();map[sym]=3;assert.equal(sym in map,true);assert.equal(Reflect.deleteProperty(map,sym),true);assert.equal(sym in map,false);
   assert.equal(P[Symbol.iterator].call({0:'v',length:1}).next().value,'v');
   el.setAttribute('a','1');Object.defineProperty(map,'0',{value:'actual',configurable:false,writable:false});assert.equal(map[0],'actual');assert.equal(Object.getOwnPropertyDescriptor(map,'0').value,'actual');assert.ok(Reflect.ownKeys(map).includes('0'));assert.equal(Reflect.deleteProperty(map,'0'),false);assert.equal(Reflect.set(map,'0','changed'),false);
   Object.defineProperty(map,'a',{get(){return 'own';},configurable:false});assert.equal(map.a,'own');assert.equal(Reflect.set(map,'a','changed'),false);assert.equal(Reflect.deleteProperty(map,'a'),false);
   assert.equal(Reflect.deleteProperty(map,'absent'),true);assert.equal(Reflect.preventExtensions(map),false);
   assert.equal(Reflect.setPrototypeOf(map,map),false);
   const owner=d.createElement('x');owner.setAttribute('cycle','1');const fresh=owner.attributes;
   const derived=Object.create(fresh);Reflect.setPrototypeOf(fresh,derived);
   assert.throws(()=>fresh.cycle,TypeError);
   Object.setPrototypeOf(fresh,P);
   const attr=d.createAttribute('a');for(const key of ['nodeType','specified']){const getter=Object.getOwnPropertyDescriptor(env.window.Attr.prototype,key).get;assert.throws(()=>getter.call({}),TypeError);assert.equal(getter.call(attr),key==='nodeType'?2:true);}
  }finally{env.reset();}
 });
}

for(const mode of ['chrome-158','spec'])test(`NamedNodeMap prototype metadata matches Chrome in ${mode}`,()=>{
 const source=readFileSync(new URL('../scripts/named-node-map-interface-probe.js',import.meta.url),'utf8'),control=JSON.parse(readFileSync(new URL('./fixtures/named-node-map-interface-chrome158.json',import.meta.url),'utf8'));
 assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
 const env=createEnvironment(undefined,{domConformance:mode});try{assert.deepEqual(JSON.parse(JSON.stringify(new Function('globalThis',`return ${source}`)(env.window))),control.result);}finally{env.reset();}
});
