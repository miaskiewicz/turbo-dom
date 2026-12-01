import assert from 'node:assert/strict';
import {installGlobals} from '../../../src/environment/install.mjs';
import vitest from '../../../src/environment/vitest.mjs';
const html='<!doctype html><base href="assets/"><label id="l" for="x">Label</label><input id="x"><div id="host"></div><a id="a" href="file">';
let assertions=0;
function equal(a,b){assert.equal(a,b);assertions++;}
for(const cssBackend of ['js','rust']) {
 const target={};const old=Object.getOwnPropertyDescriptor(target,'document');
 const a=installGlobals(target,{html,url:'https://example.test/one/',cssBackend});
 const b=installGlobals({},{html,url:'https://other.test/two/',cssBackend});
 try {
  const d=target.document;equal(target.window,target);equal(d.defaultView,target);
  equal(d.baseURI,'https://example.test/one/assets/');equal(b.env.document.baseURI,'https://other.test/two/assets/');
  target.history.pushState(null,'','/new/');equal(d.baseURI,'https://example.test/one/assets/');
  const label=d.getElementById('l'),input=d.getElementById('x');equal(label.control,input);equal(input.labels[0],label);
  const shadow=d.getElementById('host').attachShadow({mode:'closed'});
  shadow.innerHTML='<base href="ignored/"><label id="sl" for="x"></label><input id="x">';
  equal(d.baseURI,'https://example.test/new/assets/');
  equal(label.control,input);equal(shadow.querySelector('label').control,shadow.querySelector('input'));
  equal(input.labels.length,1);equal(shadow.querySelector('input').labels.length,1);
  b.env.document.body.append(label);equal(label.control,b.env.document.getElementById('x'));equal(input.labels.length,0);
  equal(b.env.document.getElementById('x').labels.length,2);
  d.head.querySelector('base').setAttribute('href','next/');equal(d.baseURI,'https://example.test/new/next/');
  a.env.reset();equal(target.document,d);equal(d.baseURI,'https://example.test/one/assets/');
  equal(d.getElementById('l').control,d.getElementById('x'));equal(d.getElementById('x').labels.length,1);
  equal(b.env.document.baseURI,'https://other.test/two/assets/');
 } finally {a.teardown();a.env.reset();b.teardown();b.env.reset();}
 equal(Object.getOwnPropertyDescriptor(target,'document'),old);
 equal(Object.hasOwn(target,'window'),false);
}
const target={};const setup=vitest.setup(target,{turboDom:{html,url:'https://vitest.test/page/'}});
equal(target.document.baseURI,'https://vitest.test/page/assets/');equal(target.document.getElementById('l').control,target.document.getElementById('x'));
setup.teardown(target);equal(Object.hasOwn(target,'document'),false);
console.log(JSON.stringify({assertions,backends:['js','rust'],vitestSetup:true}));
