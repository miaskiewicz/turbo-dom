import {test} from 'node:test';
import assert from 'node:assert/strict';
import {captureNativeCssSources,CssNativeSourcesUnavailable} from '../src/runtime/css-default-sources.mjs';
const limits={sourceUnits:20,sources:3};
function snapshot(text) {
  return {roots:[],records:[
    {id:1,parent:null,kind:'element',tag:'style',namespace:'http://www.w3.org/1999/xhtml',treeScope:0,attrs:[],element:{}},
    {id:2,parent:1,kind:'text',element:text},
  ]};
}
test('native CSS source capture rejects invalid quotas and malformed style text',()=>{
  for(const name of ['sourceUnits','sources'])for(const value of [-1,0.5,NaN,Infinity,'2'])
    assert.throws(()=>captureNativeCssSources(snapshot({_data:'x'}),{...limits,[name]:value}),/CSS source policy unavailable/);
  assert.throws(()=>captureNativeCssSources(snapshot({_data:1}),limits),error=>error instanceof CssNativeSourcesUnavailable && /unknown STYLE text/.test(error.message));
  assert.throws(()=>captureNativeCssSources(snapshot({_data:'12345'}),{...limits,sourceUnits:4}),/CSS source units exceed/);
  let reads=0;const text={};Object.defineProperty(text,'_data',{get(){reads++;return 'x';}});
  assert.throws(()=>captureNativeCssSources(snapshot(text),limits),/accessor _data/);assert.equal(reads,0);
});

test('native CSS source capture joins text and enforces source count',()=>{
  const value=snapshot({_data:'a'});
  value.records.push({id:3,parent:1,kind:'comment',element:{}},{id:4,parent:1,kind:'text',element:{_data:'bc'}});
  value.records[0].attrs=[{name:'media',prefix:'',value:'screen'},{name:'type',prefix:'',value:'text/css'}];
  const result=captureNativeCssSources(value,limits);
  assert.deepEqual(result.sources,[{id:0,text:'abc'}]);
  assert.equal(result.uses[0].ownerMedia,'screen');
  assert.equal(result.uses[0].ownerType,'text/css');
  assert.throws(()=>captureNativeCssSources(value,{...limits,sources:0}),/CSS source count exceeds/);
});

test('native CSS source capture never invokes sheet accessors',()=>{
  let reads=0;
  const owner=snapshot({_data:'x'});
  Object.defineProperty(owner.records[0].element,'__sheet',{get(){reads++;throw Error('unexpected');}});
  assert.throws(()=>captureNativeCssSources(owner,limits),/accessor __sheet/);
  const root={};Object.defineProperty(root,'adoptedStyleSheets',{get(){reads++;throw Error('unexpected');}});
  assert.throws(()=>captureNativeCssSources({records:[],roots:[{id:0,element:root}]},limits),/accessor adoptedStyleSheets/);
  assert.equal(reads,0);
});

test('native CSS source capture ignores prefixed style attributes',()=>{
  const value=snapshot({_data:'x'});
  value.records[0].attrs=[{name:'media',prefix:'p',value:'print'},{name:'type',prefix:'p',value:'bad'}];
  const result=captureNativeCssSources(value,limits);
  assert.equal(result.uses[0].ownerMedia,null);assert.equal(result.uses[0].ownerType,null);
});
