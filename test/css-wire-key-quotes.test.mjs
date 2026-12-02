import assert from 'node:assert/strict';
import test from 'node:test';
import {encodeCssWire} from '../src/runtime/css-rust-wire.mjs';

test('prequoted ABI names preserve exact ordinary and unfamiliar key bytes',()=>{
 for(const name of ['treeScope','selectorId','itemId','rootId','domainId','matches','value','abiVersion','limits','status','id','maxNesting','maxOutputUnits','maxTotalUnits','computation','scopeDepth','implicitScopeRoot','pseudo','inputUnits','targets','kind','unitBases','retainedUnits','width','height','viewport','subjectId','parentId','path','inline','hostOf','assignedSlot','unknown','__proto__','quote"','line\n','\ud800','é','42']){
  const value=Object.create(null);value[name]=[1,true,'é',null];assert.equal(encodeCssWire(value),JSON.stringify(value));
 }
});
test('prequoted ABI fields retain own descriptors and never read accessors',()=>{
 let reads=0;const value={ordinary:1};Object.defineProperty(value,'treeScope',{enumerable:true,get(){reads++;throw Error('must not read');}});
 assert.throws(()=>encodeCssWire(value),/CSS wire requires scalar own-data DTOs/);assert.equal(reads,0);
 const hidden={ordinary:1};Object.defineProperty(hidden,'selectorId',{enumerable:false,get(){reads++;throw Error('hidden getter');}});
 assert.equal(encodeCssWire(hidden),'{"ordinary":1}');assert.equal(reads,0);
});
test('private key encodings ignore inherited properties and late JSON replacement',()=>{
 let reads=0;Object.defineProperty(Object.prototype,'pollutedProbe',{configurable:true,get(){reads++;throw Error('lookup escaped');}});
 const stringify=JSON.stringify;
 try{
  JSON.stringify=()=>{throw Error('late stringify');};
  assert.equal(encodeCssWire({treeScope:1,pollutedProbe:2}),'{'+'"treeScope":1,"pollutedProbe":2}');assert.equal(reads,0);
 }finally{JSON.stringify=stringify;delete Object.prototype.pollutedProbe;}
});
test('prequoted fields preserve numeric ordering and exact reflection failures',()=>{
 const numeric=new Proxy({0:0,1:1,treeScope:2},{ownKeys(){return ['treeScope','1','0'];}});
 assert.equal(encodeCssWire(numeric),'{"0":0,"1":1,"treeScope":2}');
 const sentinel=Error('reflection sentinel'),symbol=Symbol('last');let seen=[];
 const value=new Proxy({treeScope:1,[symbol]:2},{ownKeys(t){return Reflect.ownKeys(t);},getOwnPropertyDescriptor(t,key){seen.push(key);if(key===symbol)throw sentinel;return Reflect.getOwnPropertyDescriptor(t,key);}});
 assert.throws(()=>encodeCssWire(value),error=>error===sentinel);assert.deepEqual(seen,['treeScope',symbol]);
});
