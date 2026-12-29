import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment,DocumentType} from '../src/runtime/index.mjs';
import {setParserMode} from '../src/runtime/parser.mjs';
import {readPrivateDocumentTypeIdentity} from '../src/runtime/dom.mjs';
import {serializeInner,serializeOuter} from '../src/runtime/html-serialize.mjs';
const oracle=JSON.parse(readFileSync(new URL('../harness/dom-wpt/oracles/xml-doctype-0812-chrome158-v2.json',import.meta.url)));
const fixture=readFileSync(new URL('./fixtures/xml-doctype-0812-control.js',import.meta.url));
assert.equal(createHash('sha256').update(fixture).digest('hex'),oracle.fixtureSha256);
const strictQuotes=new Map([
 ['public-quote',`<!DOCTYPE root PUBLIC 'a"b' "sys">`],
 ['system-quote',`<!DOCTYPE root PUBLIC "pub" 's"y'>`],
 ['both-quotes',`<!DOCTYPE root PUBLIC 'a"b'c' 's'y"z'>`],
 ['public-only-quote',`<!DOCTYPE root PUBLIC 'a"b'>`],
 ['system-only-quote',`<!DOCTYPE root SYSTEM 's"y'>`],
]);
function environment(parser,mode){setParserMode(parser);return createEnvironment('<!doctype html><body>',{domConformance:mode});}
for(const parser of ['native','wasm'])for(const mode of ['chrome-158','spec']){
 test(`${parser}/${mode}: doctype IDs retain all pinned literal and quote cases`,()=>{
  const{document,window}=environment(parser,mode),serializer=new window.XMLSerializer();
  try{for(const row of oracle.result.filter(row=>row.id.startsWith('node/'))){
   const label=row.id.slice(5),[name,pub,sys]=row.value.typed,dt=document.implementation.createDocumentType(name,pub,sys);
   const expected=mode==='spec'?(strictQuotes.get(label)??row.value.output):row.value.output;
   assert.equal(serializer.serializeToString(dt),expected,label);
   const xml=document.implementation.createDocument(null,'root',dt);
   assert.equal(serializer.serializeToString(xml),expected+'<root/>',label);
   assert.deepEqual([dt.name,dt.publicId,dt.systemId],[name,pub,sys]);
  }
  const parsed=new window.DOMParser().parseFromString(`<!DOCTYPE root SYSTEM 'a"b'><root/>`,'application/xml');
  assert.equal(serializer.serializeToString(parsed),(mode==='spec'?`<!DOCTYPE root SYSTEM 'a"b'>`:'<!DOCTYPE root SYSTEM "a"b">')+'<root/>');
  assert.equal(readPrivateDocumentTypeIdentity(parsed.doctype).standardQuotes,mode==='spec');
  }finally{setParserMode(null);}
 });
 test(`${parser}/${mode}: serialization ignores genuine doctype property hooks`,()=>{
  const{document,window}=environment(parser,mode),serializer=new window.XMLSerializer();
  try{for(const placement of ['own','prototype'])for(const key of ['name','publicId','systemId','nodeType']){
   const dt=document.implementation.createDocumentType('root','pub','sys'),target=placement==='own'?dt:Object.getPrototypeOf(dt),old=Object.getOwnPropertyDescriptor(target,key);let reads=0;
   Object.defineProperty(target,key,{configurable:true,get(){reads++;throw Error('guest');}});
   try{assert.equal(serializer.serializeToString(dt),'<!DOCTYPE root PUBLIC "pub" "sys">');assert.equal(reads,0);}
   finally{if(old)Object.defineProperty(target,key,old);else delete target[key];}
  }}finally{setParserMode(null);}
 });
 test(`${parser}/${mode}: ordinary HTML doctype serialization stays bare`,()=>{
  const{document,window}=environment(parser,mode);
  try{
   const dt=document.implementation.createDocumentType('root','pub','sys'),xml=document.implementation.createDocument(null,'root',dt);
   assert.equal(serializeInner(xml,false),'<!DOCTYPE root><root></root>');
   assert.equal(serializeOuter(dt,false),'<!DOCTYPE root>');
   assert.equal(new window.XMLSerializer().serializeToString(xml),'<!DOCTYPE root PUBLIC "pub" "sys"><root/>');
   const fragment=document.createDocumentFragment();fragment.append(document.createTextNode('text'));
   assert.equal(new window.XMLSerializer().serializeToString(fragment),'text');
  }finally{setParserMode(null);}
 });
}

test('private doctype snapshots are frozen copies and consult the real owner policy',()=>{
 const chrome=environment('native','chrome-158'),spec=createEnvironment('<!doctype html><body>',{domConformance:'spec'});
 try{
  const dt=chrome.document.implementation.createDocumentType('root','a"b','sys'),snapshot=readPrivateDocumentTypeIdentity(dt);
  assert.equal(Object.getPrototypeOf(snapshot),null);assert.equal(Object.isFrozen(snapshot),true);assert.equal(snapshot.standardQuotes,false);
  assert.throws(()=>{snapshot.publicId='changed';},TypeError);assert.equal(dt.publicId,'a"b');
  assert.equal(readPrivateDocumentTypeIdentity(chrome.document.body),null);
  const chromeSerializer=new chrome.window.XMLSerializer(),specSerializer=new spec.window.XMLSerializer();
  assert.equal(specSerializer.serializeToString(dt),'<!DOCTYPE root PUBLIC "a"b" "sys">');
  spec.document.adoptNode(dt);let reads=0;
  Object.defineProperty(dt,'ownerDocument',{configurable:true,get(){reads++;throw Error('guest owner');}});
  dt.__domConformance='chrome-158';
  assert.equal(chromeSerializer.serializeToString(dt),`<!DOCTYPE root PUBLIC 'a"b' "sys">`);
  assert.equal(readPrivateDocumentTypeIdentity(dt).standardQuotes,true);assert.equal(reads,0);
  chrome.document.adoptNode(dt);
  assert.equal(specSerializer.serializeToString(dt),'<!DOCTYPE root PUBLIC "a"b" "sys">');assert.equal(reads,0);
  const other=spec.document.implementation.createDocumentType('child','pub','sys');
  assert.equal(chromeSerializer.serializeToString(other),oracle.result.find(row=>row.id==='foreign/node').value);
  assert.equal(spec.window.XMLSerializer.prototype.serializeToString.call(chromeSerializer,other),'<!DOCTYPE child PUBLIC "pub" "sys">');
 }finally{setParserMode(null);}
});

test('genuine serializer subclasses and borrowed methods retain private brands',()=>{
 const{document,window}=environment('native','spec');
 try{
  const dt=document.implementation.createDocumentType('root','pub','sys');
  class Child extends window.XMLSerializer{}
  const serializer=new Child();assert.equal(serializer.serializeToString(dt),'<!DOCTYPE root PUBLIC "pub" "sys">');
  const method=window.XMLSerializer.prototype.serializeToString;
  for(const receiver of [{},Object.create(window.XMLSerializer.prototype),new Proxy(serializer,{}),null,undefined,1,'x'])assert.throws(()=>Reflect.apply(method,receiver,[dt]),TypeError);
  let reads=0;
  const fake={};for(const key of ['nodeType','name','publicId','systemId','toString'])Object.defineProperty(fake,key,{get(){reads++;throw Error('guest');}});
  const proxy=new Proxy(dt,{get(){reads++;throw Error('guest proxy');}});
  for(const node of [fake,proxy,Object.create(window.DocumentType.prototype),null,undefined,Symbol('node'),1])assert.throws(()=>serializer.serializeToString(node),TypeError);
  assert.throws(()=>serializer.serializeToString(),TypeError);assert.equal(reads,0);
 }finally{setParserMode(null);}
});

test('new quote and identity paths use captured intrinsics without repeated coercion',()=>{
 const{document,window}=environment('native','spec');let conversions=0;
 const dt=document.implementation.createDocumentType('root',{toString(){conversions++;return 'a"b';}},{toString(){conversions++;return 's"y';}}),serializer=new window.XMLSerializer();
 const index=Object.getOwnPropertyDescriptor(String.prototype,'indexOf'),includes=Object.getOwnPropertyDescriptor(String.prototype,'includes'),freeze=Object.getOwnPropertyDescriptor(Object,'freeze');let hooks=0;
 try{
  for(const[target,key]of [[String.prototype,'indexOf'],[String.prototype,'includes'],[Object,'freeze']])Object.defineProperty(target,key,{configurable:true,writable:true,value(){hooks++;throw Error('guest intrinsic');}});
  assert.equal(serializer.serializeToString(dt),`<!DOCTYPE root PUBLIC 'a"b' 's"y'>`);assert.equal(conversions,2);assert.equal(hooks,0);
 }finally{Object.defineProperty(String.prototype,'indexOf',index);Object.defineProperty(String.prototype,'includes',includes);Object.defineProperty(Object,'freeze',freeze);setParserMode(null);}
});


test('exported raw constructors cannot add guest coercion to XML identity reads',()=>{
 const{document,window}=environment('native','spec');let calls=0;
 const value={toString(){calls++;throw Error('guest identity');}},serializer=new window.XMLSerializer();
 try{
  for(const [name,pub,sys]of [[value,'pub','sys'],['root',value,'sys'],['root','pub',value]]){
   const dt=new DocumentType(document,name,pub,sys);
   assert.throws(()=>serializer.serializeToString(dt),TypeError);
   assert.throws(()=>readPrivateDocumentTypeIdentity(dt),TypeError);
  }
  assert.equal(calls,0);
  const valid=new DocumentType(document,'root','pub','sys');
  assert.equal(serializer.serializeToString(valid),'<!DOCTYPE root PUBLIC "pub" "sys">');
 }finally{setParserMode(null);}
});
