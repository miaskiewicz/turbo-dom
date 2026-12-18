import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';

test('Text creation realms match pinned Chrome across constructors, factories and adoption', () => {
  const source = readFileSync(new URL('./fixtures/text-realm-probe.js', import.meta.url), 'utf8');
  const chrome = JSON.parse(readFileSync(new URL('./fixtures/text-realm-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(chrome.executableSha256, '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(createHash('sha256').update(source).digest('hex'), chrome.probeSha256);
  const a = createEnvironment(), b = createEnvironment();
  try {assert.deepEqual(new Function(`return ${source}`)()({a:a.window,b:b.window}), chrome.result);}
  finally {a.reset();b.reset();}
});

test('deep clones preserve Text creation realm while deep imports use target realm', () => {
  const a = createEnvironment('<div>text<template>nested</template></div>'), b = createEnvironment();
  try {
    const root = a.document.querySelector('div');
    const text = root.firstChild, templateText = root.lastChild.content.firstChild;
    b.document.adoptNode(root);
    const clone = root.cloneNode(true), imported = b.document.importNode(root,true);
    for (const node of [text,templateText,clone.firstChild,clone.lastChild.content.firstChild]) {
      assert.equal(node.constructor,a.window.Text);
      assert.ok(node instanceof a.window.Text);
      assert.equal(node instanceof b.window.Text,false);
    }
    for (const node of [imported.firstChild,imported.lastChild.content.firstChild]) {
      assert.equal(node.constructor,b.window.Text);
      assert.ok(node instanceof b.window.Text);
    }
  } finally {a.reset();b.reset();}
});

test('Text realm constructors retain subclasses and fresh reset factories', () => {
  const env = createEnvironment();
  try {
    const w=env.window;
    class SubDocument extends w.Document {}
    const d=new SubDocument();
    assert.ok(d instanceof SubDocument);
    assert.equal(d.createTextNode('sub').constructor,w.Text);
    class SubParser extends w.DOMParser {}
    assert.ok(new SubParser() instanceof SubParser);
    assert.equal(new SubParser().parseFromString('<x>text</x>','text/xml').documentElement.firstChild.constructor,w.Text);
    assert.throws(()=>w.Document(),TypeError);
    assert.throws(()=>w.DOMParser(),TypeError);
    assert.throws(()=>w.XMLDocument(),TypeError);
    assert.throws(()=>new w.XMLDocument(),TypeError);
    const constructor=w.Text;
    env.reset('<p>fresh</p>');
    assert.equal(w.Text,constructor);
    assert.equal(env.document.querySelector('p').firstChild.constructor,constructor);
    assert.equal(env.document.createComment('c') instanceof w.CharacterData,true);
  } finally {env.reset();}
});


test('adopted receiver Text factories match pinned Chrome without changing owner documents', () => {
  const source=readFileSync(new URL('./fixtures/text-factory-realm-probe.js',import.meta.url),'utf8');
  const chrome=JSON.parse(readFileSync(new URL('./fixtures/text-factory-realm-chrome158-v2.json',import.meta.url),'utf8'));
  assert.equal(chrome.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);
  const a=createEnvironment(),b=createEnvironment();
  try {assert.deepEqual(new Function(`return ${source}`)()({a:a.window,b:b.window}),chrome.result);}
  finally {a.reset();b.reset();}
});

test('native CSS accepts genuine realm text and refuses prototype edits until exact restoration', async () => {
  const {createDefaultCssCapture}=await import('../src/runtime/css-default-capture.mjs');
  const {loadNativeCss}=await import('./opt-in-helpers/native.mjs');
  const policy=JSON.parse(loadNativeCss().cssRuntimePolicyV1()).snapshot;
  const env=createEnvironment('<p>text</p>'),capture=createDefaultCssCapture();
  const proto=env.window.Text.prototype,parent=Object.getPrototypeOf(proto);
  const read=()=>capture.capture(env.document,policy);
  try {
    assert.ok(read().records.some(row=>row.kind==='text'));
    proto.extra='changed';
    assert.throws(read,/unknown native prototype/);
    delete proto.extra;
    assert.doesNotThrow(read);
    Object.defineProperty(proto,'extra',{value:1,configurable:true});
    assert.throws(read,/unknown native prototype/);
    delete proto.extra;
    assert.doesNotThrow(read);
    Object.setPrototypeOf(proto,Object.create(parent));
    assert.throws(read,/unknown native prototype/);
    Object.setPrototypeOf(proto,parent);
    assert.doesNotThrow(read);
    const descriptor=Object.getOwnPropertyDescriptor(proto,'nodeType');
    let calls=0;
    try {
      Object.defineProperty(proto,'nodeType',{...descriptor,get(){calls++;throw Error('guest');}});
      assert.throws(read,/unknown native prototype/);
      assert.equal(calls,0);
    } finally {Object.defineProperty(proto,'nodeType',descriptor);}
    assert.doesNotThrow(read);
  } finally {delete proto.extra;Object.setPrototypeOf(proto,parent);env.reset();}
});


test('lazy realm globals expose real data descriptors through edits and deletion', () => {
  const a=createEnvironment(),b=createEnvironment(),c=createEnvironment();
  try {
    assert.equal(a.document.constructor,a.window.HTMLDocument);
    for(const name of ['Text','CDATASection','Document','HTMLDocument','XMLDocument','DOMParser']) {
      const descriptor=Object.getOwnPropertyDescriptor(a.window,name);
      assert.equal(descriptor.value,a.window[name]);
      assert.equal(descriptor.get,undefined);
      assert.equal(descriptor.writable,true);
      assert.equal(descriptor.enumerable,false);
      assert.equal(descriptor.configurable,true);
    }
    Object.defineProperty(b.window,'Text',{enumerable:true});
    const Constructor=b.window.Text;
    assert.equal(new Constructor('text').constructor,Constructor);
    const custom=function custom(){};
    c.window.Text=custom;
    assert.equal(c.window.Text,custom);
    delete b.window.Text;
    assert.equal(b.window.Text,undefined);
    Object.defineProperty(b.window,'Text',{value:custom,configurable:true});
    assert.equal(b.window.Text,custom);
    const fresh=createEnvironment();
    try {delete fresh.window.DOMParser;assert.equal(fresh.window.DOMParser,undefined);}
    finally {fresh.reset();}
  } finally {a.reset();b.reset();c.reset();}
});

test('private creation-window reader retains origin after adoption and rejects foreign traps', async () => {
  const {readNodeCreationWindow,Document}=await import('../src/runtime/dom.mjs');
  const a=createEnvironment(),b=createEnvironment();
  try {
    const element=a.document.createElement('i');b.document.adoptNode(element);
    const shadow=element.attachShadow({mode:'closed'});shadow.append('text');
    assert.equal(shadow.firstChild.constructor,a.window.Text);
    for(const node of [element,shadow,shadow.firstChild])assert.equal(readNodeCreationWindow(node),a.window);
    element.setAttribute('late','value');
    const attribute=element.attributes[0];
    assert.equal(attribute.ownerDocument,b.document);
    assert.equal(readNodeCreationWindow(attribute),a.window);
    assert.equal(readNodeCreationWindow(new Document()),null);
    const fake=new Proxy({},{get(){throw Error('guest')},getPrototypeOf(){throw Error('guest')}});
    assert.equal(readNodeCreationWindow(fake),null);
  } finally {a.reset();b.reset();}
});


test('public runtime calls cannot inject a creation-window record', async () => {
  const {Text,parseDocument}=await import('../src/runtime/index.mjs');
  const {createWindowTextRealm,readNodeCreationWindow}=await import('../src/runtime/dom.mjs');
  const env=createEnvironment();let calls=0;
  const forged=new Proxy({window:env.window},{get(){calls++;throw Error('guest')},getPrototypeOf(){calls++;throw Error('guest')}});
  try {
    assert.throws(()=>new Text(env.document,'text',forged),TypeError);
    assert.throws(()=>createWindowTextRealm(forged),TypeError);
    const parsed=parseDocument('<p>text</p>',forged);
    assert.equal(parsed.querySelector('p').textContent,'text');
    assert.equal(readNodeCreationWindow(parsed),null);
    assert.equal(calls,0);
  } finally {env.reset();}
});


test('already materialized shadow and template fragments keep creation origin on later writes', async () => {
  const {readNodeCreationWindow}=await import('../src/runtime/dom.mjs');
  for(const source of ['<div id="host"><template shadowrootmode="open">inside</template></div>', '<template>before<?pi data?>after</template>']) {
    const env=createEnvironment(source);
    try {
      const host=env.document.querySelector('#host');
      const fragment=host ? host.shadowRoot : env.document.querySelector('template').content;
      assert.equal(readNodeCreationWindow(fragment),env.window);
      fragment.append('later');
      assert.equal(fragment.lastChild.constructor,env.window.Text);
      assert.equal(readNodeCreationWindow(fragment.lastChild),env.window);
    } finally {env.reset();}
  }
});
