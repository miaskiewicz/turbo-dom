import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

for(const mode of ['chrome-158','spec']) {
  test(`Window named access tracks document and shadow changes in ${mode}`,()=>{
    const env=createEnvironment('<!doctype html><div id=shared></div><img name=picture>',{domConformance:mode});
    try {
      const {window,document}=env,element=document.getElementById('shared');
      assert.equal(window.shared,element);
      assert.equal('shared' in window,true);
      assert.equal(Object.hasOwn(window,'shared'),false);
      assert.equal(Object.keys(window).includes('shared'),false);
      assert.equal(window.picture,document.querySelector('img'));
      const host=document.body.appendChild(document.createElement('div'));
      const shadow=host.attachShadow({mode:'open'});
      shadow.appendChild(element);
      assert.equal(window.shared,undefined);
      document.body.appendChild(element);
      element.id='renamed';
      assert.equal(window.shared,undefined);
      assert.equal(window.renamed,element);
      element.remove();
      assert.equal(window.renamed,undefined);
    } finally {env.reset();}
  });
  test(`Window named collisions yield live collections in ${mode}`,()=>{
    const env=createEnvironment('<!doctype html><div id=shared></div><form name=shared></form>',{domConformance:mode});
    try {
      const {window,document}=env,collection=window.shared;
      assert.ok(collection instanceof window.HTMLCollection);
      assert.equal(collection.length,2);
      document.querySelector('form').remove();
      assert.equal(collection.length,1);
      assert.equal(window.shared,document.querySelector('div'));
      window.shared=17;
      assert.equal(window.shared,17);
      delete window.shared;
      assert.equal(window.shared,document.querySelector('div'));
      const div=document.createElement('div');div.setAttribute('name','ignored');document.body.appendChild(div);
      assert.equal(window.ignored,undefined);
      const svg=document.createElementNS('http://www.w3.org/2000/svg','g');svg.id='foreign';document.body.appendChild(svg);
      assert.equal(window.foreign,svg);
      document.getElementsByTagName=()=>{throw Error('author override');};
      assert.equal(window.foreign,svg);
      const intrinsic=document.createElement('div');intrinsic.id='document';document.body.appendChild(intrinsic);
      assert.equal(window.document,document);
    } finally {env.reset();}
  });
}
