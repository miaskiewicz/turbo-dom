import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {createEnvironment} from '../src/runtime/index.mjs';

test('annotation-xml PI uses parsed, changed and adopted encoding', async () => {
  const {rows}=JSON.parse(await readFile(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-html-pi-annotation/chrome-control.json',import.meta.url),'utf8'));
  const {document}=createEnvironment('<!doctype html><math><annotation-xml id="a" encoding="text/html"></annotation-xml></math>');
  const a=document.querySelector('#a');
  const out=step=>{a.innerHTML='<?p?><g/>';return {step,html:a.innerHTML,nodes:Array.from(a.childNodes,n=>[n.nodeType,n.nodeName,n.namespaceURI??null,n.ownerDocument===a.ownerDocument])}};
  assert.deepEqual(out('parsed'),rows[0]);
  a.setAttribute('encoding','application/xml');assert.deepEqual(out('changed'),rows[1]);
  a.setAttribute('encoding','APPLICATION/XHTML+XML');assert.deepEqual(out('xhtml'),rows[2]);
  document.implementation.createHTMLDocument().adoptNode(a);assert.deepEqual(out('adopted'),rows[3]);
});

test('buffer-backed annotation encoding ignores poisoned public cells', () => {
  const {document}=createEnvironment('<!doctype html><math><annotation-xml encoding="text/html" data-test="pi-poison"></annotation-xml></math>');
  const a=document.querySelector('annotation-xml'), soa=document.__buf.soa, start=soa.attrStart[a.__attrIdx], id=soa.attrValueId[start];
  a.innerHTML='<?p?>'; assert.equal(a.firstChild.nodeType,7);
  const previous=Object.getOwnPropertyDescriptor(soa.attrValues,String(id)); let touched=false;
  try {
    Object.defineProperty(soa.attrValues,String(id),{configurable:true,get(){touched=true;throw Error('getter');}});
    a.innerHTML='<?p?>';
    assert.equal(touched,false);
    assert.equal(a.firstChild.nodeType,7);
  } finally {Object.defineProperty(soa.attrValues,String(id),previous);}
});

test('annotation-xml duplicate and prefixed encoding match Chrome', async () => {
  const {out}=JSON.parse(await readFile(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-html-pi-annotation/attrs-control.json',import.meta.url),'utf8'));
  const docs=['<math><annotation-xml id="a" encoding="text/html" encoding="application/xml"></annotation-xml></math>',
    '<math><annotation-xml id="a" x:encoding="text/html"></annotation-xml></math>'];
  for(let i=0;i<docs.length;i++){
    const {document}=createEnvironment('<!doctype html>'+docs[i]),a=document.querySelector('#a');a.innerHTML='<?p?><g/>';
    assert.deepEqual({html:a.innerHTML,nodes:Array.from(a.childNodes,n=>[n.nodeType,n.nodeName,n.namespaceURI??null])},out[i]);
  }
});

test('annotation buffer reader keeps private columns and cache identity', () => {
  const {document}=createEnvironment('<!doctype html><math><annotation-xml encoding="text/html"></annotation-xml></math>');
  const a=document.querySelector('annotation-xml'),soa=document.__buf.soa,index=a.__idx;
  const descriptor=Object.getOwnPropertyDescriptor(soa,'attrNameId');let touched=false;
  try {
    Object.defineProperty(soa,'attrNameId',{configurable:true,get(){touched=true;throw Error('getter');}});
    assert.throws(()=>{document.__cache[index]=document.createElement('span');},TypeError);
    a.innerHTML='<?p?>';assert.equal(touched,false);assert.equal(a.firstChild.nodeType,7);assert.equal(document.__cache[index],a);
  } finally {Object.defineProperty(soa,'attrNameId',descriptor);}
});

test('buffer-backed unrelated attributes do not imply HTML integration', () => {
  const {document}=createEnvironment('<!doctype html><math><annotation-xml data-x="foo"></annotation-xml></math>');
  const a=document.querySelector('annotation-xml');a.innerHTML='<?p?><g/>';
  assert.equal(a.firstChild.nodeType,7);
  assert.equal(a.lastChild.namespaceURI,'http://www.w3.org/1998/Math/MathML');
});
test('private annotation snapshot retains the 4096 attribute work limit',()=>{
 for(const count of [4096,4097]){
  const attrs=Array.from({length:count-1},(_,i)=>`data-a${i}="x"`).join(' ');
  const {document}=createEnvironment(`<!doctype html><math><annotation-xml encoding="text/html" ${attrs}></annotation-xml></math>`);
  const node=document.querySelector('annotation-xml');node.innerHTML='<?p?>';assert.equal(node.firstChild.nodeType,count===4096?7:8);
 }
});
