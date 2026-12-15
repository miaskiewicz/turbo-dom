import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
import {probe} from './fixtures/table-collection-control.mjs';
const source=readFileSync(new URL('./fixtures/table-collection-control.mjs',import.meta.url));
const control=JSON.parse(readFileSync(new URL('./fixtures/table-collection-chrome158.json',import.meta.url)));
for(const mode of ['chrome','spec'])test(`table collection algorithms match Chrome158 (${mode})`,()=>{
 assert.equal(control.browser,'158.0.8127.88');assert.equal(control.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
 assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
 const env=createEnvironment('<!doctype html><body></body>',{domConformance:mode});
 try {assert.deepEqual(probe(env.window),control.result)}finally{env.reset()}
});
test('table interfaces survive lazy parsing, fragments and XML materialization',()=>{
 const env=createEnvironment('<!doctype html><table><thead><tr><th>head</th></tr></thead><tbody><tr><td>body</td></tr></tbody></table>');
 try {
  const w=env.window,t=env.document.querySelector('table'),rows=t.rows;
  assert.ok(t instanceof w.HTMLTableElement);assert.ok(t.tBodies[0] instanceof w.HTMLTableSectionElement);
  assert.ok(rows[0] instanceof w.HTMLTableRowElement);assert.ok(rows[0].cells[0] instanceof w.HTMLTableCellElement);
  const fragment=env.document.createElement('table');fragment.innerHTML='<tfoot><tr><td>x</td></tr></tfoot>';
  assert.ok(fragment.firstChild instanceof w.HTMLTableSectionElement);assert.equal(fragment.firstChild.localName,'tfoot');
  const xml=new w.DOMParser().parseFromString('<table xmlns="http://www.w3.org/1999/xhtml"><tbody><tr><th>xml</th></tr></tbody></table>','application/xml');
  const xt=xml.documentElement;assert.ok(xt instanceof w.HTMLTableElement);assert.equal(xt.rows[0].cells[0].localName,'th');
  const clone=t.cloneNode(true);assert.ok(clone instanceof w.HTMLTableElement);assert.notEqual(clone.rows,rows);assert.equal(clone.rows.length,2);
  t.removeChild(t.tBodies[0]);assert.equal(rows.length,1);assert.equal(clone.rows.length,2);
  const descriptor=Object.getOwnPropertyDescriptor(w.HTMLTableElement.prototype,'rows');assert.equal(descriptor.set,undefined);
  assert.equal(descriptor.enumerable,true);assert.equal(descriptor.configurable,true);
 }finally{env.reset()}
});
test('table accessors reject false receivers before guest conversions',()=>{
 const env=createEnvironment('<!doctype html><body></body>');let hits=0;
 try {
  const w=env.window,fake=new Proxy({},{get(){hits++;throw Error('guest')}}),index={valueOf(){hits++;return 0}};
  for(const [name,prop]of [['HTMLTableElement','tBodies'],['HTMLTableSectionElement','rows'],['HTMLTableRowElement','cells']])assert.throws(()=>Object.getOwnPropertyDescriptor(w[name].prototype,prop).get.call(fake),TypeError);
  assert.throws(()=>w.HTMLTableElement.prototype.deleteRow.call(fake,index),TypeError);assert.equal(hits,0);
 }finally{env.reset()}
});
test('table collections ignore guest names, ancestry and Array hooks',()=>{
 const env=createEnvironment('<!doctype html><table><tbody><tr><td>x</td></tr></tbody></table>');
 const includes=Array.prototype.includes;let hits=0,actual;
 try {
  const t=env.document.querySelector('table'),body=t.firstChild,row=body.firstChild;
  Object.defineProperty(body,'localName',{get(){hits++;throw Error('guest')}});
  Object.defineProperty(row,'parentNode',{get(){hits++;throw Error('guest')}});
  Array.prototype.includes=function(){hits++;throw Error('guest')};
  actual=[t.rows.length,t.tBodies.length,row.cells.length];
  t.deleteRow(0);
  actual.push(t.rows.length);
 }finally{Array.prototype.includes=includes;env.reset()}
 assert.deepEqual(actual,[1,1,1,0]);assert.equal(hits,0);
});
test('row deletion keeps custom-element disconnection reactions synchronous',()=>{
 const env=createEnvironment('<!doctype html><body></body>');
 try {
  const w=env.window,d=env.document,seen=[];
  class Child extends w.HTMLElement {disconnectedCallback(){seen.push('removed')}}
  w.customElements.define('table-child',Child);
  const t=d.createElement('table');t.innerHTML='<tbody><tr><td><table-child></table-child></td></tr></tbody>';d.body.append(t);
  t.deleteRow({valueOf(){seen.push('convert');return 0}});
  assert.deepEqual(seen,['convert','removed']);
 }finally{env.reset()}
});
