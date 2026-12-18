import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {createDefaultCssCapture} from '../src/runtime/css-default-capture.mjs';
import {captureCssSources} from '../src/runtime/css-sources.mjs';
import {loadNativeCss} from './opt-in-helpers/native.mjs';
const policy=JSON.parse(loadNativeCss().cssRuntimePolicyV1());
for(const kind of ['frozen','deleted','accessor'])test(`private data cannot leave stale admitted CSS after ${kind} diagnostic storage`,()=>{
 const env=createEnvironment('<style>p{color:red}</style><p>x</p>');
 try{
  const d=env.document, text=d.querySelector('style').firstChild,capture=createDefaultCssCapture(),snapshot=capture.capture(d,policy.snapshot);let calls=0;
  if(kind==='frozen')Object.defineProperty(text,'_data',{writable:false});
  else if(kind==='deleted')delete text._data;
  else Object.defineProperty(text,'_data',{get(){calls++;throw Error('guest');},configurable:true});
  text.data='p{color:blue}';assert.equal(text.data,'p{color:blue}');assert.equal(text.isEqualNode(d.createTextNode('p{color:blue}')),true);
  assert.equal(captureCssSources(d).status,'unsupported');
  assert.throws(()=>capture.sources(snapshot,policy.adapter.compile),/text|_data/);
  assert.throws(()=>capture.capture(d,policy.snapshot),/text|_data/);
  assert.equal(calls,0);
 }finally{env.reset();}
});
