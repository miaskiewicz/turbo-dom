import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';

test('NodeList and HTMLCollection brands match Chrome 158',()=>{
  const source=readFileSync(new URL('./fixtures/collection-interface-control.js',import.meta.url),'utf8');
  const control=JSON.parse(readFileSync(new URL('./fixtures/collection-interface-chrome158.json',import.meta.url),'utf8'));
  assert.equal(control.version,'158.0.8127.88');
  assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
  const env=createEnvironment('<!doctype html><body></body>');
  try {assert.deepEqual(JSON.parse(JSON.stringify(new Function(`return (${source})`)()(env.window))),control.result)}
  finally {env.reset()}
});

test('collection brands and index reads ignore guest traps',()=>{
  const env=createEnvironment('<!doctype html><body><span></span></body>');
  let hits=0, missing, descriptor, proto;
  try {
    const list=env.document.body.childNodes, fake=new Proxy({},{get(){hits++;throw Error('guest')}});
    assert.throws(()=>env.window.NodeList.prototype.item.call(fake,0),TypeError);
    Object.defineProperty(Object.prototype,'get',{__proto__:null,configurable:true,get(){hits++;throw Error('get')}});
    Object.defineProperty(Object.prototype,'set',{__proto__:null,configurable:true,get(){hits++;throw Error('set')}});
    Object.defineProperty(Object.prototype,'getPrototypeOf',{__proto__:null,configurable:true,get(){hits++;throw Error('trap')}});
    Object.defineProperty(Array.prototype,'99',{__proto__:null,configurable:true,get(){hits++;throw Error('index')}});
    descriptor=Object.getOwnPropertyDescriptor(list,'0');missing=list[99];proto=Object.getPrototypeOf(list);
  } finally {delete Object.prototype.get;delete Object.prototype.set;delete Object.prototype.getPrototypeOf;delete Array.prototype[99];env.reset()}
  assert.ok(descriptor.value);assert.equal(missing,undefined);assert.ok(proto);assert.equal(hits,0);
});

test('new collection wrappers ignore replaced Object.create',()=>{
  const env=createEnvironment('<!doctype html><body><span></span></body>');
  const old=Object.create;let hits=0, list, html;
  try {
    Object.create=function(){hits++;throw Error('guest')};
    list=env.document.createElement('div').childNodes;
    html=env.document.getElementsByTagName('span');
  } finally {Object.create=old;env.reset()}
  assert.equal(list.length,0);assert.equal(html.length,1);assert.equal(hits,0);
});

test('collection length follows modified prototype and receiver',()=>{
  const env=createEnvironment('<!doctype html><body><span></span></body>');
  const proto=env.window.NodeList.prototype, original=Object.getOwnPropertyDescriptor(proto,'length');
  try {
    const list=env.document.body.childNodes;
    assert.equal(list.length,1);
    Object.defineProperty(proto,'length',{configurable:true,get(){return 42}});
    assert.equal(list.length,42);
    Object.defineProperty(proto,'length',original);
    assert.throws(()=>Reflect.get(list,'length',{}),TypeError);
    Object.defineProperty(list,'length',{value:7,configurable:true});
    assert.equal(list.length,7);
  } finally {Object.defineProperty(proto,'length',original);env.reset()}
});

test('collection length handles data descriptors without inherited hooks',()=>{
  const env=createEnvironment('<!doctype html><body><span></span></body>');
  const proto=env.window.NodeList.prototype, original=Object.getOwnPropertyDescriptor(proto,'length');let hits=0, value;
  try {
    const list=env.document.body.childNodes;
    Object.defineProperty(proto,'length',{__proto__:null,configurable:true,value:12});
    Object.defineProperty(Object.prototype,'get',{__proto__:null,configurable:true,get(){hits++;throw Error('guest')}});
    value=list.length;
  } finally {delete Object.prototype.get;Object.defineProperty(proto,'length',original);env.reset()}
  assert.deepEqual([value,hits],[12,0]);
});

test('live collection methods and expandos keep browser-visible behavior',()=>{
  const env=createEnvironment('<!doctype html><body><span id="one"></span></body>');
  try {
    const w=env.window, list=env.document.body.childNodes, html=env.document.getElementsByTagName('span');
    const span=html[0], calls=[];
    list.forEach((value,index,owner)=>calls.push([value,index,owner===list]));
    assert.deepEqual(calls,[[span,0,true]]);
    assert.deepEqual([...list.keys()],[0]);assert.deepEqual([...list.values()],[span]);assert.deepEqual([...list.entries()],[[0,span]]);
    assert.equal(html.namedItem('one'),span);assert.equal(html.namedItem('missing'),null);
    assert.throws(()=>html.namedItem(),TypeError);assert.throws(()=>html.namedItem(Symbol()),TypeError);
    assert.throws(()=>w.HTMLCollection.prototype.item.call({},0),TypeError);
    assert.throws(()=>Object.getOwnPropertyDescriptor(w.NodeList.prototype,'length').get.call({}),TypeError);
    assert.equal(Reflect.set(list,'99','ignored'),true);assert.equal(list[99],undefined);
    assert.equal(Reflect.set(list,'extra',7),true);assert.equal(list.extra,7);
    assert.equal(Reflect.deleteProperty(list,'extra'),true);assert.equal(Reflect.deleteProperty(list,'99'),true);
    assert.equal(Reflect.deleteProperty(list,'0'),false);assert.equal(Reflect.defineProperty(list,'0',{value:3}),false);
    assert.equal(Reflect.set(list,'length',4),false);assert.equal(Reflect.preventExtensions(list),false);
    assert.deepEqual(Object.keys(html),['0']);assert.equal(Object.getOwnPropertyDescriptor(html,'one').value,span);
    const attrs=span.attributes;assert.deepEqual(Reflect.ownKeys(attrs),['0','length']);assert.equal(Symbol('x') in attrs,false);
    assert.equal(Symbol.iterator in attrs,true);assert.equal([...attrs].length,1);assert.equal(attrs.item(0).name,'id');
    assert.equal(attrs.toString(),'[object NamedNodeMap]');
    for (const name of ['forEach','entries','keys','values']) assert.equal(attrs[name],undefined);
    const htmlLength=Object.getOwnPropertyDescriptor(w.HTMLCollection.prototype,'length').get;
    assert.equal(htmlLength.call(html),1);
    const inherited=Object.create(w.NodeList.prototype);Object.defineProperty(inherited,'length',{get(){return 9}});
    Object.setPrototypeOf(list,inherited);assert.equal(list.length,9);
  } finally {env.reset()}
});

test('collection prototype watches writes, deletion and prototype changes',()=>{
  const env=createEnvironment('<!doctype html><body><span></span></body>');
  const proto=env.window.HTMLCollection.prototype, parent=Object.getPrototypeOf(proto), list=env.document.getElementsByTagName('span');
  let hits=0;
  try {
    assert.equal(list.length,1);
    Object.defineProperty(Object.prototype,'get',{__proto__:null,configurable:true,get(){hits++;throw Error('guest')}});
    Object.defineProperty(proto,'marker',{__proto__:null,value:4,writable:true,configurable:true});
    proto.marker=5;assert.equal(list.marker,5);
    delete proto.marker;assert.equal(list.marker,undefined);
    Object.setPrototypeOf(proto,parent);assert.equal(list.length,1);
  } finally {delete Object.prototype.get;delete proto.marker;Object.setPrototypeOf(proto,parent);env.reset()}
  assert.equal(hits,0);
});
