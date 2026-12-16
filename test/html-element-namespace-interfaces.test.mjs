import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

const html='http://www.w3.org/1999/xhtml';
for(const mode of ['chrome-158','spec'])test(`HTML interfaces follow namespace and retain their base in ${mode}`,()=>{
  const env=createEnvironment('<!doctype html><span></span>',{domConformance:mode});
  try {
    const {window,document}=env;
    assert.notEqual(window.HTMLElement,window.Element);
    assert.equal(Object.getPrototypeOf(window.HTMLElement.prototype),window.Element.prototype);
    assert.throws(()=>new window.HTMLElement(),TypeError);
    for(const namespace of [html,null,'urn:test','http://www.w3.org/2000/svg','http://www.w3.org/1998/Math/MathML']) {
      const element=document.createElementNS(namespace,'span');
      assert.equal(element instanceof window.Element,true);
      assert.equal(element instanceof window.HTMLElement,namespace===html);
      assert.equal(element instanceof window.HTMLSpanElement,namespace===html);
      assert.equal(element.cloneNode() instanceof window.HTMLElement,namespace===html);
    }
    for(const [tag,name] of [['div','HTMLDivElement'],['body','HTMLBodyElement'],['h2','HTMLHeadingElement'],['input','HTMLInputElement'],['textarea','HTMLTextAreaElement'],['select','HTMLSelectElement'],['a','HTMLAnchorElement'],['table','HTMLTableElement']]) {
      const element=document.createElement(tag);
      assert.equal(element instanceof window[name],true);
      assert.equal(element instanceof window.HTMLElement,true);
      assert.equal(Object.getPrototypeOf(window[name].prototype),window.HTMLElement.prototype);
    }
    const xml=new window.DOMParser().parseFromString(`<span xmlns="${html}"/>`,'application/xml');
    assert.equal(xml.documentElement instanceof window.HTMLElement,true);
    assert.equal(document.querySelector('span') instanceof window.HTMLElement,true);
    const foreign=new window.DOMParser().parseFromString('<span/>','application/xml');
    assert.equal(foreign.documentElement instanceof window.HTMLElement,false);
  } finally {env.reset();}
});

for(const mode of ['chrome-158','spec'])test(`select exposes its native value setter in ${mode}`,()=>{
  const env=createEnvironment('<select><option value="a">A</option><option value="b">B</option></select>',{domConformance:mode});
  try {
    const {window,document}=env;
    const select=document.querySelector('select');
    const fresh=document.createElement('select');
    fresh.innerHTML=select.innerHTML;
    for(const element of [select,fresh,select.cloneNode(true)]) {
      assert.equal(Object.getPrototypeOf(element),window.HTMLSelectElement.prototype);
      const descriptor=Object.getOwnPropertyDescriptor(Object.getPrototypeOf(element),'value');
      assert.equal(typeof descriptor.get,'function');
      assert.equal(typeof descriptor.set,'function');
      assert.equal(descriptor.enumerable,true);
      assert.equal(descriptor.configurable,true);
      descriptor.set.call(element,'b');
      assert.equal(element.value,'b');
      assert.equal(element.options[1].selected,true);
    }
    assert.throws(()=>new window.HTMLSelectElement(),TypeError);
    assert.equal(document.createElementNS(null,'select') instanceof window.HTMLSelectElement,false);
  } finally {env.reset();}
});
