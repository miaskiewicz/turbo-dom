import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';

test('classList token operations match Chrome 158',()=>{
  const source=readFileSync(new URL('./fixtures/classlist-token-control.js',import.meta.url),'utf8');
  const control=JSON.parse(readFileSync(new URL('./fixtures/classlist-token-chrome158.json',import.meta.url),'utf8'));
  assert.equal(control.version,'158.0.8127.88');
  assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
  const env=createEnvironment('<!doctype html><body></body>');
  try {assert.deepEqual(JSON.parse(JSON.stringify(new Function(`return (${source})`)()(env.window))),control.result)}
  finally {env.reset()}
});

test('classList accessors reject impostors without invoking guest traps',()=>{
  const env=createEnvironment('<!doctype html><body></body>');let hits=0;
  try {
    const descriptor=Object.getOwnPropertyDescriptor(env.window.Element.prototype,'classList');
    const impostor=new Proxy({},{get(){hits++;throw Error('guest')},set(){hits++;throw Error('guest')}});
    assert.throws(()=>descriptor.get.call(impostor),TypeError);
    assert.throws(()=>descriptor.set.call(impostor,'a'),TypeError);
    const list=env.document.body.classList;
    assert.throws(()=>list.add.call(impostor,'a'),TypeError);
    assert.equal(hits,0);
  } finally {env.reset()}
});

test('classList token reads ignore poisoned string and reflect helpers',()=>{
  const env=createEnvironment('<!doctype html><body class="alpha beta"></body>');
  const list=env.document.body.classList, oldSlice=String.prototype.slice, oldTest=RegExp.prototype.test, oldGet=Reflect.get;
  let hits=0, found, text;
  try {
    String.prototype.slice=function(){hits++;throw Error('slice')};
    RegExp.prototype.test=function(){hits++;throw Error('test')};
    Reflect.get=function(){hits++;throw Error('get')};
    found=list.contains('alpha');text=list.value;
  } finally {String.prototype.slice=oldSlice;RegExp.prototype.test=oldTest;Reflect.get=oldGet;env.reset()}
  assert.deepEqual([found,text,hits],[true,'alpha beta',0]);
});

test('classList proxy ignores poisoned descriptor and out-of-range hooks',()=>{
  const env=createEnvironment('<!doctype html><body class="alpha"></body>');
  const list=env.document.body.classList;let hits=0, descriptor, missing, item, prototype;
  try {
    Object.defineProperty(Object.prototype,'get',{__proto__:null,configurable:true,get(){hits++;throw Error('get')}});
    Object.defineProperty(Object.prototype,'set',{__proto__:null,configurable:true,get(){hits++;throw Error('set')}});
    Object.defineProperty(Object.prototype,'getPrototypeOf',{__proto__:null,configurable:true,get(){hits++;throw Error('trap')}});
    Object.defineProperty(Array.prototype,'99',{__proto__:null,configurable:true,get(){hits++;throw Error('index')}});
    descriptor=Object.getOwnPropertyDescriptor(list,'0');
    missing=list[99];item=list.item(99);prototype=Object.getPrototypeOf(list);
  } finally {
    delete Object.prototype.get;delete Object.prototype.set;delete Object.prototype.getPrototypeOf;delete Array.prototype[99];env.reset();
  }
  assert.equal(descriptor.value,'alpha');assert.equal(missing,undefined);assert.equal(item,null);
  assert.ok(prototype);assert.equal(hits,0);
});

test('classList membership ignores poisoned Set methods',()=>{
  const env=createEnvironment('<!doctype html><body class="alpha beta"></body>');
  const list=env.document.body.classList, oldHas=Set.prototype.has, oldAdd=Set.prototype.add;
  let hits=0, found, text;
  try {
    Set.prototype.has=function(){hits++;throw Error('has')};
    Set.prototype.add=function(){hits++;throw Error('add')};
    found=list.contains('alpha');list.add('gamma');list.remove('beta');text=list.value;
  } finally {Set.prototype.has=oldHas;Set.prototype.add=oldAdd;env.reset()}
  assert.deepEqual([found,text,hits],[true,'alpha gamma',0]);
});
