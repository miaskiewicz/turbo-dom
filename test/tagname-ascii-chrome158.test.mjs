import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';

test('tag-name matching uses HTML ASCII folding and XML case sensitivity',()=>{
 const source=readFileSync(new URL('./fixtures/tagname-ascii-control.js',import.meta.url),'utf8');
 const chrome=JSON.parse(readFileSync(new URL('./fixtures/tagname-ascii-chrome158.json',import.meta.url),'utf8'));
 assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);
 const env=createEnvironment('<!doctype html><body></body>');
 try {assert.deepEqual(new Function(`return (${source})`)()(env.document),chrome.result);} finally {env.reset();}
});

test('retained tag collections keep their initial document mode after adoption',()=>{
 const source=readFileSync(new URL('./fixtures/tagname-adoption-control.js',import.meta.url),'utf8');
 const chrome=JSON.parse(readFileSync(new URL('./fixtures/tagname-adoption-chrome158.json',import.meta.url),'utf8'));
 assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);
 const env=createEnvironment('<!doctype html><body></body>');
 try {assert.deepEqual(new Function(`return (${source})`)()(env.document),chrome.result);} finally {env.reset();}
});
test('tag folding does not call a page-replaced lower-case method',()=>{
 const env=createEnvironment('<!doctype html><body><div></div></body>'),old=String.prototype.toLowerCase;let calls=0;
 try {String.prototype.toLowerCase=function(){calls++;throw Error('guest')};assert.equal(env.document.getElementsByTagName('DIV').length,1);assert.equal(calls,0);}
 finally {String.prototype.toLowerCase=old;env.reset();}
});
test('tag query converts an object argument once',()=>{
 const env=createEnvironment('<!doctype html><body><div></div></body>');let calls=0;
 try {const arg={toString(){calls++;return 'DIV'}};const list=env.document.body.getElementsByTagName(arg);assert.equal(calls,1);assert.equal(list.length,1);assert.equal(calls,1);}
 finally {env.reset();}
});
