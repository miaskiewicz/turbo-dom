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

test('buffer-backed annotation encoding refuses poisoned cells without invoking them', () => {
  const {document}=createEnvironment('<!doctype html><math><annotation-xml encoding="text/html" data-test="pi-poison"></annotation-xml></math>');
  const a=document.querySelector('annotation-xml'), soa=document.__buf.soa, start=soa.attrStart[a.__attrIdx], id=soa.attrValueId[start];
  a.innerHTML='<?p?>'; assert.equal(a.firstChild.nodeType,7);
  const previous=Object.getOwnPropertyDescriptor(soa.attrValues,String(id)); let touched=false;
  try {
    Object.defineProperty(soa.attrValues,String(id),{configurable:true,get(){touched=true;throw Error('getter');}});
    a.innerHTML='<?p?>';
    assert.equal(touched,false);
    assert.equal(a.firstChild.nodeType,8);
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

test('annotation buffer reader rejects changed columns and cache identity', () => {
  for(const kind of ['column','cache']){
    const {document}=createEnvironment(`<!doctype html><math><annotation-xml encoding="text/html" data-case="${kind}"></annotation-xml></math>`);
    const a=document.querySelector('annotation-xml'),soa=document.__buf.soa,index=a.__idx;
    let touched=false, restore;
    if(kind==='column'){
      const descriptor=Object.getOwnPropertyDescriptor(soa,'attrNameId');
      Object.defineProperty(soa,'attrNameId',{configurable:true,get(){touched=true;throw Error('getter');}});
      restore=()=>Object.defineProperty(soa,'attrNameId',descriptor);
    } else {
      const previous=document.__cache[index];document.__cache[index]=document.createElement('span');
      restore=()=>{document.__cache[index]=previous;};
    }
    try {a.innerHTML='<?p?>';assert.equal(touched,false);assert.equal(a.firstChild.nodeType,8);}
    finally {restore();}
  }
});

test('buffer-backed unrelated attributes do not imply HTML integration', () => {
  const {document}=createEnvironment('<!doctype html><math><annotation-xml data-x="foo"></annotation-xml></math>');
  const a=document.querySelector('annotation-xml');a.innerHTML='<?p?><g/>';
  assert.equal(a.firstChild.nodeType,7);
  assert.equal(a.lastChild.namespaceURI,'http://www.w3.org/1998/Math/MathML');
});
