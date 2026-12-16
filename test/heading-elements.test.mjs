import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

for (const mode of ['chrome-158','spec']) {
  test(`heading interfaces preserve names and namespaces in ${mode}`, () => {
    const env=createEnvironment('<!doctype html><h3>title</h3>',{domConformance:mode});
    try {
      const {window,document}=env;
      assert.throws(()=>new window.HTMLHeadingElement(),TypeError);
      for (let rank=1;rank<=6;rank++) {
        const node=document.createElement(`h${rank}`);
        assert.equal(Object.getPrototypeOf(node),window.HTMLHeadingElement.prototype);
        assert.equal(String(node),'[object HTMLHeadingElement]');
        assert.ok(node instanceof window.HTMLElement);
        assert.equal(node.cloneNode().localName,`h${rank}`);
      }
      assert.equal(String(document.querySelector('h3')),'[object HTMLHeadingElement]');
      const svg=document.createElementNS('http://www.w3.org/2000/svg','h3');
      assert.equal(svg instanceof window.HTMLHeadingElement,false);
      for(const [tag,name] of [['html','HTMLHtmlElement'],['body','HTMLBodyElement'],['div','HTMLDivElement']]) {
        const node=document.createElement(tag);
        assert.equal(node.constructor,window[name]);
        assert.equal(String(node),`[object ${name}]`);
        assert.throws(()=>new window[name](),TypeError);
        assert.equal(document.createElementNS('urn:test',tag) instanceof window[name],false);
      }
    } finally {env.reset();}
  });
}
