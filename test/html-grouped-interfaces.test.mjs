import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

test('grouped HTML interfaces accept their tags and reject unrelated HTML and SVG',()=>{
 const env=createEnvironment();
 try {
  const {window,document}=env;
  for(const [name,tags] of [['HTMLQuoteElement',['q','blockquote']],['HTMLModElement',['ins','del']],['HTMLMediaElement',['audio','video']]]) {
   const Type=window[name];
   for(const tag of tags)assert.equal(document.createElement(tag) instanceof Type,true,`${tag} is ${name}`);
   assert.equal(document.createElement('div') instanceof Type,false);
   assert.equal(document.createElementNS('http://www.w3.org/2000/svg',tags[0]) instanceof Type,false);
   assert.equal({localName:tags[0]} instanceof Type,false);
  }
 } finally {env.reset();}
});
