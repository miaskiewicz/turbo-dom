import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('document getElementById argument rules match Chrome',()=>{
  const expected=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-getelementbyid/getelementbyid-chrome.json',import.meta.url),'utf8')).result;
  const {document,window}=createEnvironment(),d=document.implementation.createHTMLDocument(),body=d.body;body.innerHTML='<i id=""></i><i id="null"></i><i id="undefined"></i><i id="x"></i>';
  const a=[];for(const value of ['',null,undefined,'missing']){const n=d.getElementById(value);a.push(n===null?null:n.id)}
  let missing;try{d.getElementById()}catch(e){missing=e.name}let symbol;try{d.getElementById(Symbol())}catch(e){symbol=e.name}
  let calls=0,n=d.getElementById({toString(){calls++;body.lastChild.id='changed';return 'changed'}}),before=0,brand;
  try{window.Document.prototype.getElementById.call({}, {toString(){before++;return'x'}})}catch(e){brand=e.name}
  let thrown;try{d.getElementById({toString(){throw Error('convert')}})}catch(e){thrown=e.message}
  assert.deepEqual({a,missing,symbol,calls,converted:n&&n.id,before,brand,thrown},expected);
});
