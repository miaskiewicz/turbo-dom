import test from 'node:test';
import assert from 'node:assert/strict';
import {Buffer} from '../src/runtime/buffer.mjs';
import {getParser} from '../src/runtime/parser.mjs';
function input(){return {nodeType:[1],ns:[0],tagId:[0],tagNames:['input'],firstChild:[-1],nextSib:[-1],textId:[-1],strings:[],pubId:[-1],sysId:[-1],attrStart:[0],attrCount:[1],attrNameId:[0],attrNames:['name'],attrValueId:[0],attrValues:['g'],attrPrefixId:[0],attrPrefixes:['']};}
test('private parser attribute columns ignore later source mutation',()=>{
 const raw=input(),buffer=new Buffer(raw);raw.attrStart[0]=-1;raw.attrCount[0]=0;raw.attrNameId[0]=10;raw.attrValueId[0]=10;raw.attrPrefixId[0]=10;
 assert.equal(buffer.attrGetPlain(0,'name'),'g');
});
test('invalid parser attribute columns fail before accessor runs',()=>{
 const raw=input();let calls=0;Object.defineProperty(raw.attrNameId,'0',{get(){calls++;throw Error('guest');}});
 const guarded=new Buffer(raw);assert.throws(()=>guarded.attrGetPlain(0,'name'),/Invalid parser attribute index/);assert.equal(calls,0);
 const malformed=input();malformed.attrCount[0]=2;const malformedBuffer=new Buffer(malformed);assert.throws(()=>malformedBuffer.attrGetPlain(0,'other'),/Invalid parser attribute range/);
 const badIndex=input();badIndex.attrValueId[0]=8;const badBuffer=new Buffer(badIndex);assert.throws(()=>badBuffer.attrGetPlain(0,'name'),/Invalid parser attribute index/);
 const unused=input();unused.attrNameId.push(999);unused.attrValueId.push(999);unused.attrPrefixId.push(999);assert.equal(new Buffer(unused).attrGetPlain(0,'name'),'g');
 const second=input();for(const key of ['nodeType','ns','tagId','firstChild','nextSib','textId','pubId','sysId','attrStart','attrCount'])second[key].push(second[key][0]);second.attrStart[1]=-1;second.attrCount[1]=7;const secondBuffer=new Buffer(second);assert.equal(secondBuffer.attrGetPlain(0,'name'),'g');assert.equal(secondBuffer.attrGetPlain(1,'name'),null);
});
test('adoption reads private parser attributes after source columns change',async()=>{
 const {createEnvironment}=await import('../src/runtime/index.mjs');
 const first=createEnvironment('<body><input name="safe"></body>').document,second=createEnvironment('<body></body>').document;
 const input=first.body.firstElementChild,soa=first.__buf.soa,start=soa.attrStart[input.__attrIdx],old=soa.attrValueId[start];
 try { soa.attrValueId[start]=soa.attrValues.length+7;second.adoptNode(input);assert.equal(input.getAttribute('name'),'safe'); }
 finally { soa.attrValueId[start]=old; }
});

test('unused malformed table and column cells do not reject a valid attribute',()=>{
 const raw=input();let calls=0;
 Object.defineProperty(raw.attrNameId,'1',{configurable:true,get(){calls++;throw Error('guest');}});
 Object.defineProperty(raw.attrNames,'1',{configurable:true,get(){calls++;throw Error('guest');}});
 const buffer=new Buffer(raw);assert.equal(buffer.attrGetPlain(0,'name'),'g');assert.equal(calls,0);
});

test('unused missing attribute columns remain compatible',()=>{
 const empty=input();empty.attrStart=[-1];empty.attrCount=undefined;empty.attrNameId=undefined;empty.attrNames=undefined;empty.attrValueId=undefined;empty.attrValues=undefined;empty.attrPrefixId=undefined;empty.attrPrefixes=undefined;
 const noAttrs=new Buffer(empty);assert.equal(noAttrs.attrGetPlain(0,'name'),null);assert.equal(noAttrs.attrGet(0,'name'),null);assert.equal(noAttrs.attrHas(0,'name'),false);assert.deepEqual(noAttrs.attrs(0),[]);
 const has=input();has.attrValueId=undefined;has.attrValues=undefined;has.attrPrefixId=undefined;has.attrPrefixes=undefined;
 assert.equal(new Buffer(has).attrHas(0,'name'),true);
 const get=input();get.attrPrefixId=undefined;get.attrPrefixes=undefined;assert.equal(new Buffer(get).attrGet(0,'name'),'g');
});

test('wide typed parser columns preserve values without truncation',()=>{
 const raw=input();raw.nodeType=new Int32Array([1, 999, 2]);raw.attrCount=new Float64Array([1, 1.5, 2]);
 const buffer=new Buffer(raw);
 assert.equal(buffer.nodeType(0),1);assert.equal(buffer.nodeType(1),999);assert.equal(buffer.nodeType(2),2);
 assert.equal(buffer.attrGetPlain(0,'name'),'g');
});
test('same-kind typed column snapshots ignore poisoned public methods and tags',()=>{
 const raw=input();raw.nodeType=new Uint8Array([1]);raw.attrStart=new Int32Array([0]);raw.attrCount=new Uint32Array([1]);raw.attrNameId=new Uint32Array([0]);raw.attrValueId=new Uint32Array([0]);raw.attrPrefixId=new Uint32Array([0]);let calls=0;
 Object.defineProperty(raw.nodeType,Symbol.toStringTag,{get(){calls++;throw Error('tag');}});
 const typed=Object.getPrototypeOf(Uint8Array.prototype),original=Object.getOwnPropertyDescriptor(typed,'set');
 try{Object.defineProperty(typed,'set',{...original,value(){calls++;throw Error('set');}});const buffer=new Buffer(raw);raw.attrValueId[0]=99;assert.equal(buffer.nodeType(0),1);assert.equal(buffer.attrGetPlain(0,'name'),'g');assert.equal(calls,0);}
 finally{Object.defineProperty(typed,'set',original);}
});
test('bulk snapshots accept foreign typed arrays and detached empty views',async()=>{
 const vm=await import('node:vm');const raw=input();raw.nodeType=vm.runInNewContext('new Uint8Array([1])');let calls=0;
 Object.defineProperty(raw.nodeType,'constructor',{get(){calls++;throw Error('constructor');}});
 assert.equal(new Buffer(raw).nodeType(0),1);assert.equal(calls,0);
 const detached=input();detached.nodeType=new Uint8Array([1]);structuredClone(detached.nodeType.buffer,{transfer:[detached.nodeType.buffer]});
 assert.equal(new Buffer(detached).length,0);
});
test('fresh packed tables do not call indexed prototype setters',()=>{
 const raw=getParser().parseBuffer('<p id="safe">text</p>');const old=Object.getOwnPropertyDescriptor(Array.prototype,'0');let calls=0,buffer;
 try{Object.defineProperty(Array.prototype,'0',{configurable:true,set(){calls++;}});buffer=new Buffer(raw);}
 finally{if(old)Object.defineProperty(Array.prototype,'0',old);else delete Array.prototype[0];}
 assert.equal(calls,0);assert.ok(buffer.length>0);
});
test('fresh packed tables reject non-string decoded cells lazily',()=>{
 const raw=getParser().parseBuffer('<p id="safe">text</p>');const old=Object.getOwnPropertyDescriptor(TextDecoder.prototype,'decode');let buffer;
 try{Object.defineProperty(TextDecoder.prototype,'decode',{...old,value(){return {bad:true};}});buffer=new Buffer(raw);}
 finally{Object.defineProperty(TextDecoder.prototype,'decode',old);}
 assert.throws(()=>buffer.tagName(0),/Invalid parser table cell/);
});
test('private column readers reject malformed accessed cells without guest code',()=>{
 for(const field of ['textId','pubId','sysId']){
  const raw=input();raw[field]=['bad'];const buffer=new Buffer(raw);
  assert.throws(()=>field==='textId'?buffer.text(0):field==='pubId'?buffer.publicId(0):buffer.systemId(0),TypeError);
 }
 const empty=input();empty.attrStart=[-1];assert.equal(new Buffer(empty).attributeCount(0),0);
 const missing=input();missing.attrStart=undefined;assert.throws(()=>new Buffer(missing).attributeCount(0),TypeError);
 const invalid=input();invalid.attrCount=[-1];assert.throws(()=>new Buffer(invalid).attributeCount(0),TypeError);
 const ns=input();ns.ns=[999];assert.equal(new Buffer(ns).ns(0),'');
});

test('materializing private attributes skips replaced Array constructor and index setters',()=>{
 const buffer=new Buffer(input()),oldArray=globalThis.Array,oldZero=Object.getOwnPropertyDescriptor(Array.prototype,'0');let calls=0,result;
 try {
  Object.defineProperty(Array.prototype,'0',{configurable:true,set(){calls++;throw Error('guest setter');}});
  globalThis.Array=function(){calls++;throw Error('guest constructor');};
  result=buffer.attrs(0);
 } finally {
  globalThis.Array=oldArray;
  if(oldZero)Object.defineProperty(Array.prototype,'0',oldZero);else delete Array.prototype[0];
 }
 assert.equal(calls,0);
 assert.deepEqual(result,[{name:'name',value:'g',prefix:''}]);
});

test('attribute snapshots reject malformed used cells without invoking accessors',()=>{
 for(const field of ['attrNameId','attrNames','attrValueId','attrValues','attrPrefixId','attrPrefixes']){
  const raw=input();let calls=0;
  Object.defineProperty(raw[field],'0',{configurable:true,get(){calls++;throw Error('guest');}});
  const buffer=new Buffer(raw);
  assert.throws(()=>buffer.attrs(0),TypeError,field);
  assert.equal(calls,0,field);
 }
});
test('attribute snapshots accept prefixed rows and reject malformed ranges',()=>{
 const raw=input();raw.attrPrefixes=['x'];
 const buffer=new Buffer(raw);
 assert.equal(buffer.attrGetPlain(0,'name'),null);
 assert.equal(buffer.attrGet(0,'name'),'g');
 assert.deepEqual(buffer.attrs(0),[{name:'name',value:'g',prefix:'x'}]);
 for(const field of ['attrNameId','attrValueId','attrPrefixId']){
  const bad=input();bad[field]=[];
  assert.throws(()=>new Buffer(bad).attrs(0),TypeError,field);
 }
});

test('wide parser columns retain valid cells and reject invalid accessed values',()=>{
 for(const invalid of [-1,1.5,NaN,Infinity,4294967296]){
  const raw=input();raw.attrValueId=new Float64Array([invalid]);
  const buffer=new Buffer(raw);
  assert.throws(()=>buffer.attrGetPlain(0,'name'),TypeError,String(invalid));
 }
 const raw=input();raw.attrValueId=new Float64Array([0,4294967296]);
 const buffer=new Buffer(raw);assert.equal(buffer.attrGetPlain(0,'name'),'g');
});
test('missing required attribute tables fail when read, not during construction',()=>{
 for(const field of ['attrNames','attrValues','attrPrefixes']){
  const raw=input();raw[field]=undefined;
  const buffer=new Buffer(raw);
  assert.throws(()=>buffer.attrs(0),TypeError,field);
 }
});
